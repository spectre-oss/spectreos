#!/usr/bin/env python3
"""Build a focused real MotionScene WASM harness for browser packet tests."""
from pathlib import Path
import os
import subprocess
import tempfile

root = Path(__file__).resolve().parents[1]
fixture = root / 'codes/apps/bhoo-web/android-motion/android_motion_layout.rs'
packet = root / 'codes/apps/bhoo-web/src/packet.rs'
crate = root / 'codes/libs/ui/libbhoo'
with tempfile.TemporaryDirectory(prefix='bhoo-motion-wasm-') as tmp:
    work = Path(tmp)
    (work / 'src').mkdir()
    (work / 'res/xml').mkdir(parents=True)
    source_res = root / 'codes/apps/bhoo-web/android-motion/res'
    scene = (source_res / 'xml/preview_scene.xml').read_text()
    scene = scene.replace('<Transform app:transformPivotTarget="@id/marker" />',
                          '<Transform app:transformPivotTarget="@id/marker" android:rotationY="0" />', 1)
    scene = scene.replace('<Motion app:transitionPathRotate="-90" />',
                          '<Transform android:rotationY="60" /><Motion app:transitionPathRotate="-90" />', 1)
    (work / 'res/xml/preview_scene.xml').write_text(scene)
    authored = work / 'src/authored.rs'
    subprocess.run(['python', str(root/'tools/import-android-layout.py'), str(source_res/'layout/preview.xml'),
        str(authored), '--resources', str(work/'res'), '--resources', str(source_res)], cwd=root, check=True)
    (work / 'Cargo.toml').write_text(f'''[package]
name = "bhoo-motion-browser-check"
version = "0.1.0"
edition = "2024"
[lib]
crate-type = ["cdylib"]
[dependencies]
bhoo = {{ package = "libbhoo", path = "{crate}", default-features = false }}
''')
    (work / 'src/lib.rs').write_text(f'''use std::cell::RefCell;
use bhoo::{{DrawCommand, Input, Rect, Ui, android_xml::{{LayoutState, MotionProperty}}}};
mod fixture {{ include!("{fixture}"); pub fn first_edge() -> MotionTransition {{ MOTION_TRANSITIONS[0] }} }}
mod authored {{ include!("{authored}"); pub fn first_edge() -> MotionTransition {{ MOTION_TRANSITIONS[0] }} }}
mod packet {{ include!("{packet}"); }}
thread_local! {{ static PACKET: RefCell<Vec<u8>> = const {{ RefCell::new(Vec::new()) }}; }}
#[unsafe(no_mangle)] pub extern "C" fn motion_frame(progress: f32, rotation: f32) -> u32 {{
 let mut state=LayoutState::default(); fixture::install_motion_scenes(&mut state);
 state.set_motion_auto_transition_enabled("motion",false);
 for name in ["compact", "expanded"] {{
  let mut set=state.clone_motion_constraint_set("motion",name).unwrap();
  assert!(set.set_view_property("moving", MotionProperty::RotationY, rotation));
  assert!(state.update_motion_constraint_set("motion",name,set));
 }}
 state.set_motion_progress("motion",progress);
 let mut ui=Ui::default(); let bounds=Rect {{x:0.0,y:0.0,width:348.0,height:220.0}};
 let commands=ui.frame(Input::default(),bounds,0.0,|frame| {{ fixture::LAYOUT.render(frame,bounds,&mut state); }});
 assert_eq!(commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {{..}})), rotation != 0.0);
 PACKET.with(|packet| {{ let mut packet=packet.borrow_mut(); packet::encode(&ui,&commands,&mut packet,0); packet.as_ptr() as u32 }})
}}
#[unsafe(no_mangle)] pub extern "C" fn packet_len() -> u32 {{ PACKET.with(|p| p.borrow().len() as u32) }}
#[unsafe(no_mangle)] pub extern "C" fn motion_xml_frame(progress: f32, rotated: u32) -> u32 {{
 let mut state=LayoutState::default();
 let edge=if rotated != 0 {{ authored::first_edge() }} else {{ fixture::first_edge() }};
 let root=if rotated != 0 {{ &authored::LAYOUT }} else {{ &fixture::LAYOUT }};
 state.install_motion_transitions("motion",Box::leak(Box::new([edge])));
 state.set_motion_auto_transition_enabled("motion",false);state.set_motion_progress("motion",progress);
 let mut ui=Ui::default(); let bounds=Rect {{x:0.0,y:0.0,width:348.0,height:220.0}};
 let commands=ui.frame(Input::default(),bounds,0.0,|frame| {{ root.render(frame,bounds,&mut state); }});
 if commands.iter().any(|c| matches!(c,DrawCommand::PushProjective {{..}})) != (rotated != 0) {{ return 0; }}
 PACKET.with(|packet| {{ let mut packet=packet.borrow_mut(); packet::encode(&ui,&commands,&mut packet,0); packet.as_ptr() as u32 }})
}}
''')
    subprocess.run(['cargo', 'build', '--offline', '--target', 'wasm32-unknown-unknown', '--manifest-path', str(work/'Cargo.toml'),
                    '--target-dir', str(crate/'target')], check=True, cwd=root)
    wasm = crate/'target/wasm32-unknown-unknown/debug/bhoo_motion_browser_check.wasm'
    subprocess.run(['python', str(root/'tools/test-bhoo-projective-browser.py')], check=True,
                   cwd=root, env={**os.environ, 'BHOO_MOTION_WASM': str(wasm)})
