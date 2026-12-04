use bhoo::*;
mod fixture { include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_listview.rs")); }
const VIEW:Rect=Rect{x:0.,y:0.,width:300.,height:220.};
const BOUNDS:Rect=Rect{x:0.,y:0.,width:300.,height:200.};
fn draw(ui:&mut Ui,state:&mut android_xml::LayoutState,input:Input)->Option<&'static str>{let mut action=None;ui.frame(input,VIEW,0.,|f|{action=fixture::LAYOUT.render(f,BOUNDS,state);});action}
fn click(ui:&mut Ui,state:&mut android_xml::LayoutState,y:f32,t:f64)->Option<&'static str>{draw(ui,state,Input {pointer:Some([40.,y]),pressed:true,time:t,..Input::default()});draw(ui,state,Input {pointer:Some([40.,y]),released:true,time:t+0.01,..Input::default()})}
#[test]
fn xml_entries_multiple_choice_disabled_and_dividers() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();draw(&mut ui,&mut state,Input::default());
    assert_eq!(state.list_items["workspaces_list"].len(),13);
    assert_eq!(click(&mut ui,&mut state,24.,0.1),Some("workspaces_list"));
    assert_eq!(click(&mut ui,&mut state,73.,0.2),Some("workspaces_list"));
    assert_eq!(state.list_checked["workspaces_list"],vec![0,1]);
    assert_eq!(click(&mut ui,&mut state,24.,0.3),Some("workspaces_list"));assert_eq!(state.list_checked["workspaces_list"],vec![1]);
    state.list_enabled.insert("workspaces_list".into(),vec![true,false]);
    assert_eq!(click(&mut ui,&mut state,73.,0.4),None);assert_eq!(state.list_checked["workspaces_list"],vec![1]);
    assert_eq!(state.list_clicked["workspaces_list"],0);
}
#[test]
fn single_choice_replaces_old_check_and_none_does_not_check() {
    static SINGLE:android_xml::Node=android_xml::Node{relative_rules:&[android_xml::RelativeRule {kind:88,anchor:"singleChoice"}],..fixture::LAYOUT};
    static NONE:android_xml::Node=android_xml::Node{relative_rules:&[],..fixture::LAYOUT};
    for (layout,expected) in [(&SINGLE,vec![1]),(&NONE,vec![])] {
        let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();state.list_items.insert("workspaces_list".into(),vec!["One".into(),"Two".into()]);
        let draw=|ui:&mut Ui,state:&mut android_xml::LayoutState,input|{ui.frame(input,VIEW,0.,|f|{layout.render(f,BOUNDS,state);})};
        draw(&mut ui,&mut state,Input::default());
        for (i,y) in [24.,73.].into_iter().enumerate(){let t=i as f64*0.1+0.1;draw(&mut ui,&mut state,Input {pointer:Some([40.,y]),pressed:true,time:t,..Input::default()});draw(&mut ui,&mut state,Input {pointer:Some([40.,y]),released:true,time:t+0.01,..Input::default()});}
        assert_eq!(state.list_checked["workspaces_list"],expected);
    }
}
#[test]
fn virtual_list_touch_scroll_does_not_activate_and_clamps_after_data_change() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.list_items.insert("workspaces_list".into(),(0..100_000).map(|i|format!("Item {i}")).collect());
    draw(&mut ui,&mut state,Input::default());assert!(ui.semantics().len()<10);
    let touch=|y,pressed,released,time|Input {pointer:Some([100.,y]),pointer_kind:PointerKind::Touch,pressed,released,time,..Input::default()};
    draw(&mut ui,&mut state,touch(180.,true,false,0.1));draw(&mut ui,&mut state,touch(40.,false,false,0.2));
    assert_eq!(draw(&mut ui,&mut state,touch(40.,false,true,0.3)),None);assert!(state.list_clicked.is_empty());assert!(state.offsets["workspaces_list"]>50.0);
    state.list_items.insert("workspaces_list".into(),vec!["Only".into()]);draw(&mut ui,&mut state,Input {time:1.0,..Input::default()});
    assert!(ui.semantics().iter().any(|n|n.label.as_ref()=="Only"));
}

mod row_template { include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_spinner_dropdown_row.rs")); }
#[test]
fn xml_adapter_rows_wrap_resize_and_keep_item_selection() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    let long="A much longer workspace name that wraps across several lines and makes the second XML list row taller than its neighbors";
    state.list_items.insert("workspaces_list".into(),vec!["Short".into(),long.into(),"Last".into()]);
    row_template::install_drawables(&mut state);state.image_scales.insert("switcher_day".into(),0.5);
    state.set_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate {row:&row_template::LAYOUT,text_id:"spinner_title"})).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f| {fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Image {..})));
    let short=ui.semantics().iter().find(|n|n.label.as_ref()=="Short").unwrap().bounds;
    let long_row=ui.semantics().iter().find(|n|n.label.as_ref()==long).unwrap().bounds;
    assert!(long_row.height>short.height,"{} <= {}",long_row.height,short.height);
    assert!((long_row.y-short.y-short.height-1.0).abs()<0.01,"divider must separate rows");
    assert_eq!(click(&mut ui,&mut state,long_row.y+10.,0.1),Some("workspaces_list"));assert_eq!(state.list_checked["workspaces_list"],vec![1]);
    state.image_scales.insert("switcher_day".into(),1.5);draw(&mut ui,&mut state,Input {time:0.2,..Input::default()});
    let resized=ui.semantics().iter().find(|n|n.label.as_ref()=="Short").unwrap().bounds;
    assert!(resized.height>short.height,"image density must invalidate cached row heights");
}
#[test]
fn list_template_rejects_interactive_children_or_missing_text_binding() {
    static INTERACTIVE:android_xml::Node=android_xml::Node {clickable:true,..row_template::LAYOUT};
    let mut state=android_xml::LayoutState::default();
    assert!(state.set_list_item_template("x",Some(android_xml::ListItemTemplate {row:&INTERACTIVE,text_id:"spinner_title"})).is_err());
    assert!(state.set_list_item_template("x",Some(android_xml::ListItemTemplate {row:&row_template::LAYOUT,text_id:"unknown"})).is_err());
}

#[test]
fn wrap_content_list_measures_xml_row_heights_and_dividers() {
    static LIST:android_xml::Node=android_xml::Node {height:android_xml::Size::Wrap,..fixture::LAYOUT};
    static AFTER:android_xml::Node=android_xml::Node {id:"after",text:"After",height:android_xml::Size::Dp(20.0),..row_template::LAYOUT.children[0]};
    static ROOT:android_xml::Node=android_xml::Node {id:"root",kind:android_xml::Kind::Linear,height:android_xml::Size::Match,horizontal:false,children:&[LIST,AFTER],padding_edges:[0.;4],content_gravity:[0,0],..row_template::LAYOUT};
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.list_items.insert("workspaces_list".into(),vec!["One".into(),"Two".into()]);
    state.set_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate {row:&row_template::LAYOUT,text_id:"spinner_title"})).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{ROOT.render(f,BOUNDS,&mut state);});
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Text {text,bounds,..} if text.as_ref()=="After" && (bounds.y-129.0).abs()<0.01)),"following view should start after both 64dp rows and one divider");
}

#[test]
fn stable_list_adapter_ids_keep_choices_and_validate_updates() {
    let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    let names=|items:&[&str]|items.iter().map(|s|s.to_string()).collect::<Vec<_>>();
    state.set_list_adapter(id,names(&["A","B","C"]),Some(vec![10,20,30]),Some(vec![true,false,true])).unwrap();
    state.list_checked.insert(id.into(),vec![0,2]);state.list_clicked.insert(id.into(),2);
    state.set_list_adapter(id,names(&["C","A","B"]),Some(vec![30,10,20]),Some(vec![true,true,false])).unwrap();
    assert_eq!(state.list_checked[id],vec![1,0]);assert_eq!(state.list_clicked[id],0);
    assert!(!state.list_enabled[id][2]);
    assert!(state.set_list_adapter(id,names(&["X","Y"]),Some(vec![1,1]),None).is_err());
    assert!(state.set_list_adapter(id,names(&["X"]),Some(vec![1,2]),None).is_err());
    assert_eq!(state.list_items[id],names(&["C","A","B"]));assert_eq!(state.list_checked[id],vec![1,0]);
    state.set_list_adapter(id,names(&["A","B"]),Some(vec![10,20]),None).unwrap();
    assert_eq!(state.list_checked[id],vec![0]);assert!(!state.list_clicked.contains_key(id));
    state.set_list_adapter(id,names(&["B"]),None,None).unwrap();assert_eq!(state.list_checked[id],vec![0]);
    state.set_list_adapter(id,vec![],None,None).unwrap();assert!(!state.list_checked.contains_key(id));
}
#[test]
fn adapter_reorder_during_press_does_not_activate_another_item() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.set_list_adapter(id,vec!["A".into(),"B".into()],Some(vec![10,20]),None).unwrap();
    draw(&mut ui,&mut state,Input::default());draw(&mut ui,&mut state,Input {pointer:Some([40.,24.]),pressed:true,time:0.1,..Input::default()});
    state.set_list_adapter(id,vec!["B".into(),"A".into()],Some(vec![20,10]),None).unwrap();
    assert_eq!(draw(&mut ui,&mut state,Input {pointer:Some([40.,24.]),released:true,time:0.2,..Input::default()}),None);
    assert!(!state.list_clicked.contains_key(id));
}

#[test]
fn directional_navigation_skips_disabled_rows_scrolls_and_activates() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.list_items.insert("workspaces_list".into(),(0..20).map(|i|format!("Item {i}")).collect());
    state.list_enabled.insert("workspaces_list".into(),(0..20).map(|i|i!=1 && i!=19).collect());
    draw(&mut ui,&mut state,Input::default());click(&mut ui,&mut state,24.,0.1);
    let key=|key,time|Input {time,key:Some(KeyInput {key,pressed:true,repeat:false,shift:false}),..Input::default()};
    draw(&mut ui,&mut state,key(Key::Down,0.2));draw(&mut ui,&mut state,Input {time:0.21,..Input::default()});
    assert!(ui.semantics().iter().any(|n|n.label.as_ref()=="Item 2" && n.focused));
    assert_eq!(draw(&mut ui,&mut state,key(Key::Enter,0.3)),Some("workspaces_list"));assert_eq!(state.list_checked["workspaces_list"],vec![0,2]);
    draw(&mut ui,&mut state,key(Key::End,0.4));draw(&mut ui,&mut state,Input {time:0.41,..Input::default()});
    assert!(ui.semantics().iter().any(|n|n.label.as_ref()=="Item 18" && n.focused));assert!(state.offsets["workspaces_list"]>0.0);
    draw(&mut ui,&mut state,key(Key::PageUp,0.5));draw(&mut ui,&mut state,Input {time:0.51,..Input::default()});
    let page=ui.semantics().iter().find(|n|n.focused).unwrap();assert_ne!(page.label.as_ref(),"Item 18");
    draw(&mut ui,&mut state,key(Key::Home,0.6));draw(&mut ui,&mut state,Input {time:0.61,..Input::default()});
    assert!(ui.semantics().iter().any(|n|n.label.as_ref()=="Item 0" && n.focused));assert_eq!(state.offsets["workspaces_list"],0.0);
}

#[test]
fn navigation_scrolls_to_variable_height_xml_row() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.list_items.insert("workspaces_list".into(),vec!["Start".into(),"A very long workspace name requiring many lines in this row to verify the list uses the actual measured height for movement".into(),"Final".into()]);
    state.set_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate {row:&row_template::LAYOUT,text_id:"spinner_title"})).unwrap();
    draw(&mut ui,&mut state,Input::default());click(&mut ui,&mut state,20.,0.1);
    let key=|key,time|Input {time,key:Some(KeyInput {key,pressed:true,repeat:false,shift:false}),..Input::default()};
    draw(&mut ui,&mut state,key(Key::End,0.2));draw(&mut ui,&mut state,Input {time:0.21,..Input::default()});
    let last=ui.semantics().iter().find(|n|n.label.as_ref()=="Final" && n.focused).unwrap().bounds;
    assert!(last.y>=0.0 && last.y+last.height<=BOUNDS.height);assert!(state.offsets["workspaces_list"]>0.0);
    assert_eq!(draw(&mut ui,&mut state,key(Key::Enter,0.3)),Some("workspaces_list"));assert_eq!(state.list_checked["workspaces_list"],vec![0,2]);
}

#[test]
fn long_press_fires_once_and_does_not_trigger_short_click() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.list_long_click_enabled.insert("workspaces_list".into(),true);
    draw(&mut ui,&mut state,Input::default());
    let touch=|pressed,released,time|Input {pointer:Some([40.,24.]),pointer_kind:PointerKind::Touch,pressed,released,time,..Input::default()};
    draw(&mut ui,&mut state,touch(true,false,0.1));
    assert_eq!(draw(&mut ui,&mut state,touch(false,false,0.59)),None);assert!(!state.list_long_clicked.contains_key("workspaces_list"));
    assert_eq!(draw(&mut ui,&mut state,touch(false,false,0.61)),Some("workspaces_list"));assert_eq!(state.list_long_clicked.remove("workspaces_list"),Some(0));
    assert_eq!(draw(&mut ui,&mut state,touch(false,false,1.0)),None);
    assert_eq!(draw(&mut ui,&mut state,touch(false,true,1.1)),None);assert!(!state.list_clicked.contains_key("workspaces_list"));assert!(state.list_checked["workspaces_list"].is_empty());
}
#[test]
fn long_press_is_cancelled_by_scroll_movement_disable_or_adapter_update() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_long_click_enabled.insert(id.into(),true);
    draw(&mut ui,&mut state,Input::default());
    let touch=|x,y,pressed,released,time|Input {pointer:Some([x,y]),pointer_kind:PointerKind::Touch,pressed,released,time,..Input::default()};
    draw(&mut ui,&mut state,touch(40.,100.,true,false,0.1));draw(&mut ui,&mut state,touch(40.,60.,false,false,0.2));
    assert_eq!(draw(&mut ui,&mut state,touch(40.,60.,false,false,0.7)),None);draw(&mut ui,&mut state,touch(40.,60.,false,true,0.8));assert!(!state.list_long_clicked.contains_key(id));
    state.offsets.insert(id.into(),0.0);state.list_enabled.insert(id.into(),vec![false]);draw(&mut ui,&mut state,Input {time:1.0,..Input::default()});
    draw(&mut ui,&mut state,touch(40.,24.,true,false,1.1));assert_eq!(draw(&mut ui,&mut state,touch(40.,24.,false,false,1.7)),None);draw(&mut ui,&mut state,touch(40.,24.,false,true,1.8));
    assert!(!state.list_long_clicked.contains_key(id));
    state.list_enabled.remove(id);draw(&mut ui,&mut state,touch(40.,24.,true,false,2.0));
    state.set_list_adapter(id,vec!["Replacement".into()],None,None).unwrap();
    assert_eq!(draw(&mut ui,&mut state,touch(40.,24.,false,false,2.6)),None);assert!(!state.list_long_clicked.contains_key(id));
}

mod header {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_list_header.rs"));}
mod footer {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_list_footer.rs"));}
fn fixed_views()->(Vec<android_xml::ListFixedView>,Vec<android_xml::ListFixedView>) {
    (vec![android_xml::ListFixedView {view:&header::LAYOUT,selectable:false,label:"Workspaces"}],vec![android_xml::ListFixedView {view:&footer::LAYOUT,selectable:true,label:"End of workspaces"}])
}
#[test]
fn fixed_views_scroll_and_select_without_changing_item_indices() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),vec!["One".into()]);let (headers,footers)=fixed_views();state.set_list_fixed_views(id,headers,footers).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Text {text,..} if text.as_ref()=="Workspaces")));
    let item=ui.semantics().iter().find(|n|n.label.as_ref()=="One").unwrap().bounds;assert_eq!(item.y,57.0);
    assert_eq!(click(&mut ui,&mut state,24.,0.1),None);
    assert_eq!(click(&mut ui,&mut state,80.,0.2),Some(id));assert_eq!(state.list_checked[id],vec![0]);
    let foot=ui.semantics().iter().find(|n|n.label.as_ref()=="End of workspaces").unwrap().bounds;assert_eq!(foot.y,106.0);
    assert_eq!(click(&mut ui,&mut state,foot.y+20.,0.3),Some(id));assert_eq!(state.list_fixed_clicked[id],(true,0));assert_eq!(state.list_checked[id],vec![0]);
}
#[test]
fn fixed_view_dividers_obey_xml_flags_and_hold_survives_same_layout_update() {
    static NO_DIVIDERS:android_xml::Node=android_xml::Node {relative_rules:&[android_xml::RelativeRule {kind:88,anchor:"multipleChoice"},android_xml::RelativeRule {kind:89,anchor:"false"},android_xml::RelativeRule {kind:90,anchor:"false"}],..fixture::LAYOUT};
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),vec!["One".into()]);state.list_long_click_enabled.insert(id.into(),true);
    let (headers,footers)=fixed_views();state.set_list_fixed_views(id,headers,footers).unwrap();
    let draw=|ui:&mut Ui,state:&mut android_xml::LayoutState,input|{let mut action=None;ui.frame(input,VIEW,0.,|f|{action=NO_DIVIDERS.render(f,BOUNDS,state);});action};
    draw(&mut ui,&mut state,Input::default());assert_eq!(ui.semantics().iter().find(|n|n.label.as_ref()=="One").unwrap().bounds.y,56.0);assert_eq!(ui.semantics().iter().find(|n|n.label.as_ref()=="End of workspaces").unwrap().bounds.y,104.0);
    let touch=|pressed,time|Input {pointer:Some([30.,75.]),pointer_kind:PointerKind::Touch,pressed,time,..Input::default()};
    draw(&mut ui,&mut state,touch(true,0.1));let (headers,footers)=fixed_views();state.set_list_fixed_views(id,headers,footers).unwrap();
    assert_eq!(draw(&mut ui,&mut state,touch(false,0.61)),Some(id));assert_eq!(state.list_long_clicked[id],0);
}
#[test]
fn multiple_fixed_views_and_empty_adapter_are_measured_and_clickable() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),vec![]);let (mut headers,mut footers)=fixed_views();headers.push(headers[0]);footers.push(footers[0]);state.set_list_fixed_views(id,headers,footers).unwrap();
    draw(&mut ui,&mut state,Input::default());let labels:Vec<_>=ui.semantics().iter().filter(|n|n.label.as_ref()=="End of workspaces").collect();assert_eq!(labels.len(),2);assert_eq!(labels[0].bounds.y,114.0);assert_eq!(labels[1].bounds.y,171.0);
    assert_eq!(click(&mut ui,&mut state,190.,0.1),Some(id));assert_eq!(state.list_fixed_clicked[id],(true,1));
}

#[test]
fn footer_reached_by_touch_scroll_and_wrap_content_includes_fixed_views() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),(0..10).map(|i|format!("Item {i}")).collect());let (headers,footers)=fixed_views();state.set_list_fixed_views(id,headers,footers).unwrap();
    draw(&mut ui,&mut state,Input::default());
    let touch=|y,pressed,released,time|Input {pointer:Some([80.,y]),pointer_kind:PointerKind::Touch,pressed,released,time,..Input::default()};
    for j in 0..4 {let t=0.1+j as f64*0.5;draw(&mut ui,&mut state,touch(180.,true,false,t));draw(&mut ui,&mut state,touch(30.,false,false,t+0.1));draw(&mut ui,&mut state,touch(30.,false,true,t+0.2));}
    let end=ui.semantics().iter().find(|n|n.label.as_ref()=="End of workspaces").unwrap().bounds;
    assert_eq!(click(&mut ui,&mut state,(end.y+end.height*0.5).min(195.),3.0),Some(id));assert_eq!(state.list_fixed_clicked[id],(true,0));
    static LIST:android_xml::Node=android_xml::Node {height:android_xml::Size::Wrap,..fixture::LAYOUT};
    static AFTER:android_xml::Node=android_xml::Node {id:"after",text:"After",height:android_xml::Size::Dp(20.0),..row_template::LAYOUT.children[0]};
    static ROOT:android_xml::Node=android_xml::Node {id:"root",kind:android_xml::Kind::Linear,height:android_xml::Size::Match,horizontal:false,children:&[LIST,AFTER],padding_edges:[0.;4],content_gravity:[0,0],..row_template::LAYOUT};
    state.list_items.insert(id.into(),vec!["One".into()]);state.offsets.insert(id.into(),0.0);
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{ROOT.render(f,BOUNDS,&mut state);});
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Text {text,bounds,..} if text.as_ref()=="After" && (bounds.y-162.0).abs()<0.01)));
}

#[test]
fn default_rows_wrap_text_and_update_visible_geometry_when_changed() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    let long="A long title which must wrap across multiple lines so the Android simple list item expands to show its complete text";
    state.list_items.insert(id.into(),vec!["Short".into(),long.into(),"Last".into()]);
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    let first=ui.semantics().iter().find(|n|n.label.as_ref()=="Short").unwrap().bounds;let second=ui.semantics().iter().find(|n|n.label.as_ref()==long).unwrap().bounds;
    assert_eq!(first.height,48.0);assert!(second.height>48.0);assert!((second.y-first.y-49.0).abs()<0.01);
    assert!(commands.iter().filter(|c|matches!(c,DrawCommand::Text {text,..} if long.contains(text.as_ref()) && !text.is_empty())).count()>=2);
    state.list_items.get_mut(id).unwrap()[1]="Changed".into();draw(&mut ui,&mut state,Input {time:0.1,..Input::default()});
    assert_eq!(ui.semantics().iter().find(|n|n.label.as_ref()=="Changed").unwrap().bounds.height,48.0);
}
#[test]
fn navigation_measures_offscreen_wrapping_target_before_focusing() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    let long="The final workspace has a long title that wraps several times and must be brought fully into the visible list area after navigation";
    let mut items=(0..8).map(|i|format!("Item {i}")).collect::<Vec<_>>();items.push(long.into());state.list_items.insert(id.into(),items);
    draw(&mut ui,&mut state,Input::default());click(&mut ui,&mut state,24.,0.1);
    draw(&mut ui,&mut state,Input {time:0.2,key:Some(KeyInput {key:Key::End,pressed:true,repeat:false,shift:false}),..Input::default()});
    draw(&mut ui,&mut state,Input {time:0.21,..Input::default()});
    let target=ui.semantics().iter().find(|n|n.label.as_ref()==long && n.focused).unwrap().bounds;
    assert!(target.height>48.0 && target.y>=0.0 && target.y+target.height<=BOUNDS.height,"{target:?}");
}

#[test]
fn large_default_list_measures_only_visible_wrapping_rows() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    let long="A long workspace name that wraps across multiple lines and expands this row";
    state.list_items.insert(id.into(),(0..100_000).map(|i|if i==99_999 {long.into()}else{format!("Item {i}")}).collect());
    state.offsets.insert(id.into(),(99_995.0_f32)*49.0);
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    assert!(ui.semantics().len()<10);assert!(commands.len()<120);
    // Scroll to the final item; the newly discovered taller row updates the extent.
    draw(&mut ui,&mut state,Input {time:0.2,pointer:Some([100.,100.]),scroll:[0.,400.],..Input::default()});
    let last=ui.semantics().iter().find(|n|n.label.as_ref()==long).unwrap().bounds;
    assert!(last.height>48.0);assert!(ui.semantics().len()<10);
}

#[test]
fn default_rows_remeasure_when_list_width_changes() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    let name="A workspace name that fits a wide list but wraps in a narrow list";state.list_items.insert(id.into(),vec![name.into()]);
    ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});let wide=ui.semantics().iter().find(|n|n.label.as_ref()==name).unwrap().bounds.height;
    ui.frame(Input {time:0.1,..Input::default()},VIEW,0.,|f|{fixture::LAYOUT.render(f,Rect {width:150.,..BOUNDS},&mut state);});let narrow=ui.semantics().iter().find(|n|n.label.as_ref()==name).unwrap().bounds.height;
    assert!(narrow>wide,"wide {wide}, narrow {narrow}");
}

#[test]
fn large_xml_adapter_measures_visible_rows_and_reacts_to_edits() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),(0..100_000).map(|i|format!("Workspace {i}")).collect());
    state.set_list_item_template(id,Some(android_xml::ListItemTemplate {row:&row_template::LAYOUT,text_id:"spinner_title"})).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    assert!(ui.semantics().len()<10);assert!(commands.len()<200);
    let initial=ui.semantics().iter().find(|n|n.label.as_ref()=="Workspace 0").unwrap().bounds.height;
    let long="A newly edited workspace with a much longer title that has to wrap over several lines";
    state.list_items.get_mut(id).unwrap()[0]=long.into();draw(&mut ui,&mut state,Input {time:0.1,..Input::default()});
    let changed=ui.semantics().iter().find(|n|n.label.as_ref()==long).unwrap().bounds.height;assert!(changed>initial);
    state.offsets.insert(id.into(),99_996.0*49.0);
    draw(&mut ui,&mut state,Input {time:0.2,..Input::default()});
    assert!(ui.semantics().iter().any(|n|n.label.as_ref().starts_with("Workspace 9999")));assert!(ui.semantics().len()<10);
}

mod stateful_item {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_gridview_item.rs"));}
#[test]
fn list_xml_item_receives_activated_background_without_leaking_to_other_rows() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.list_items.insert(id.into(),vec!["A".into(),"B".into()]);stateful_item::install_drawables(&mut state);
    state.set_list_item_template(id,Some(android_xml::ListItemTemplate {row:&stateful_item::LAYOUT,text_id:"grid_item_title"})).unwrap();
    draw(&mut ui,&mut state,Input::default());assert_eq!(click(&mut ui,&mut state,24.,0.1),Some(id));
    let commands=ui.frame(Input {time:0.2,..Input::default()},VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    let activated=commands.iter().filter(|c|matches!(c,DrawCommand::RoundedRect {color:Color(168,213,178,255),..})).count();
    let normal=commands.iter().filter(|c|matches!(c,DrawCommand::RoundedRect {color:Color(228,241,231,255),..})).count();
    assert_eq!(activated,1);assert_eq!(normal,1);
}

#[test]
fn list_item_bindings_follow_stable_ids_and_do_not_leak() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.set_list_adapter(id,vec!["One".into(),"Two".into()],Some(vec![10,20]),None).unwrap();stateful_item::install_drawables(&mut state);
    state.set_list_item_template(id,Some(android_xml::ListItemTemplate {row:&stateful_item::LAYOUT,text_id:"grid_item_title"})).unwrap();
    let mut binding=android_xml::AdapterItemBinding::default();binding.text.insert("grid_item_subtitle".into(),"Private".into());state.set_list_item_binding(id,0,Some(binding)).unwrap();
    state.set_list_adapter(id,vec!["Two".into(),"One".into()],Some(vec![20,10]),None).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    let target=ui.semantics().iter().find(|n|n.label.as_ref()=="One").unwrap().bounds;
    assert_eq!(commands.iter().filter(|c|matches!(c,DrawCommand::Text {text,..} if text.as_ref()=="Private")).count(),1);
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Text {text,bounds,..} if text.as_ref()=="Private" && bounds.y>=target.y && bounds.y<target.y+target.height)));
}

mod team_item {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_gridview_team_item.rs"));}
#[test]
fn list_supports_mixed_default_and_per_item_xml_layouts() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();let id="workspaces_list";
    state.set_list_adapter(id,vec!["One".into(),"Two".into()],Some(vec![10,20]),None).unwrap();team_item::install_drawables(&mut state);
    let mut binding=android_xml::AdapterItemBinding::default();binding.template=Some(android_xml::ListItemTemplate {row:&team_item::LAYOUT,text_id:"team_title"});binding.text.insert("team_subtitle".into(),"Team".into());state.set_list_item_binding(id,1,Some(binding)).unwrap();
    let commands=ui.frame(Input::default(),VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    let one=ui.semantics().iter().find(|n|n.label.as_ref()=="One").unwrap().bounds;let two=ui.semantics().iter().find(|n|n.label.as_ref()=="Two").unwrap().bounds;
    assert_eq!(one.height,48.0);assert_eq!(two.height,64.0);assert_eq!(two.y,49.0);
    assert!(commands.iter().any(|c|matches!(c,DrawCommand::Text {text,..} if text.as_ref()=="Team")));
}
mod interactive_row {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_list_interactive_row.rs"));}
#[test]
fn interactive_row_checkbox_retains_state_by_stable_id() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.set_list_adapter("workspaces_list",vec!["First".into(),"Second".into()],Some(vec![10,20]),None).unwrap();
    state.set_interactive_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"})).unwrap();
    draw(&mut ui,&mut state,Input::default());
    let p=Some([264.,28.]);draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:1.,..Input::default()});
    assert_eq!(draw(&mut ui,&mut state,Input{pointer:p,released:true,time:1.01,..Input::default()}),Some("workspaces_list"));
    assert_eq!(state.list_control_clicked["workspaces_list"],(0,"row_check"));
    assert_eq!(state.list_item_control_checked("workspaces_list",10,"row_check"),Some(true));
    assert!(state.list_clicked.get("workspaces_list").is_none());
    state.set_list_adapter("workspaces_list",vec!["Second".into(),"First".into()],Some(vec![20,10]),None).unwrap();
    draw(&mut ui,&mut state,Input{time:1.2,..Input::default()});
    assert_eq!(state.list_item_control_checked("workspaces_list",10,"row_check"),Some(true));
    assert_eq!(state.list_item_control_checked("workspaces_list",20,"row_check"),Some(false));
    state.set_list_adapter("workspaces_list",vec!["Second".into(),"First".into()],None,None).unwrap();
    assert_eq!(state.list_item_control_checked("workspaces_list",1,"row_check"),Some(true));
    state.set_list_adapter("workspaces_list",vec!["Second".into(),"First".into()],Some(vec![20,10]),None).unwrap();
    assert_eq!(state.list_item_control_checked("workspaces_list",10,"row_check"),Some(true));
}
mod interactive_header {include!(concat!(env!("CARGO_MANIFEST_DIR"),"/../../apps/bhoo-web/src/android_list_interactive_header.rs"));}
#[test]
fn fixed_header_switch_keeps_state_without_activating_header() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.set_list_fixed_views("workspaces_list",vec![android_xml::ListFixedView{view:&interactive_header::LAYOUT,selectable:true,label:"Notifications"}],vec![]).unwrap();
    draw(&mut ui,&mut state,Input::default());let r=ui.semantics().iter().find(|node|node.role==Role::Switch).unwrap().bounds;let p=Some([r.x+r.width/2.,r.y+r.height/2.]);
    draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:1.,..Input::default()});
    assert_eq!(draw(&mut ui,&mut state,Input{pointer:p,released:true,time:1.01,..Input::default()}),Some("workspaces_list"));
    assert_eq!(state.list_fixed_control_clicked["workspaces_list"],(false,0,"header_switch"));
    assert_eq!(state.list_fixed_control_checked("workspaces_list",false,0,"header_switch"),Some(true));
    assert!(state.list_fixed_clicked.get("workspaces_list").is_none());assert!(state.list_clicked.get("workspaces_list").is_none());
    draw(&mut ui,&mut state,Input{time:1.1,..Input::default()});
    assert_eq!(state.list_fixed_control_checked("workspaces_list",false,0,"header_switch"),Some(true));
}
#[test]
fn per_item_interactive_template_follows_binding_and_state_on_reorder() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.set_list_adapter("workspaces_list",vec!["First".into(),"Second".into()],Some(vec![10,20]),None).unwrap();
    let mut binding=android_xml::AdapterItemBinding::default();binding.template=Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"});
    assert!(state.set_list_item_binding("workspaces_list",1,Some(binding.clone())).is_err());
    state.set_interactive_list_item_binding("workspaces_list",1,Some(binding)).unwrap();
    draw(&mut ui,&mut state,Input::default());let switches=ui.semantics().iter().filter(|node|node.role==Role::Checkbox).collect::<Vec<_>>();assert_eq!(switches.len(),1);let r=switches[0].bounds;let p=Some([r.x+r.width/2.,r.y+r.height/2.]);
    draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:1.,..Input::default()});draw(&mut ui,&mut state,Input{pointer:p,released:true,time:1.01,..Input::default()});
    assert_eq!(state.list_control_clicked["workspaces_list"],(1,"row_check"));assert_eq!(state.list_item_control_checked("workspaces_list",20,"row_check"),Some(true));
    state.set_list_adapter("workspaces_list",vec!["Second".into(),"First".into()],Some(vec![20,10]),None).unwrap();
    draw(&mut ui,&mut state,Input{time:1.2,..Input::default()});assert_eq!(state.list_item_control_checked("workspaces_list",20,"row_check"),Some(true));assert_eq!(ui.semantics().iter().filter(|node|node.role==Role::Checkbox).count(),1);
}
#[test]
fn scroll_position_stays_stable_when_upstream_unmeasured_row_expands() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    let mut items:Vec<String>=(0..200).map(|i|format!("Row {i}")).collect();
    items[49]="Long wrapping row forty-nine that spans multiple wrapped lines inside a narrow list viewport to trigger a large height expansion when discovered".into();
    state.set_list_adapter("workspaces_list",items,None,None).unwrap();
    // Jump directly to row 50 so rows 0..49 remain unmeasured at the 48dp estimate.
    state.offsets.insert("workspaces_list".into(),50.0*49.0);
    draw(&mut ui,&mut state,Input{time:0.1,..Input::default()});
    let y50_before=ui.semantics().iter().find(|n|n.label.as_ref()=="Row 50").expect("row 50 visible").bounds.y;
    // Scroll upward by 20px so unmeasured tall row 49 enters the top of the viewport.
    draw(&mut ui,&mut state,Input{pointer:Some([40.,100.]),scroll:[0.,-20.],time:0.2,..Input::default()});
    let y50_after=ui.semantics().iter().find(|n|n.label.as_ref()=="Row 50").expect("row 50 still visible").bounds.y;
    assert!((y50_after-(y50_before+20.0)).abs()<1.5,"row 50 should move by exact scroll delta (+20), not jump when row 49 expands: before={y50_before}, after={y50_after}");
    assert!(state.offsets["workspaces_list"]>50.0*49.0,"scroll offset must absorb row 49 expansion above anchor: {}",state.offsets["workspaces_list"]);
    let row49=ui.semantics().iter().find(|n|n.label.as_ref().starts_with("Long wrapping row forty-nine")).expect("row 49 visible");
    assert!((row49.bounds.height-19.0).abs()<1.5,"only the bottom 19px sliver of expanded row 49 should peek in above row 50: {}",row49.bounds.height);

    // Also verify touch drag stays continuous when dragging upward into another tall unmeasured row.
    state.list_items.get_mut("workspaces_list").unwrap()[48]="Another very long wrapping row forty-eight that expands well beyond the forty-eight dp initial height estimate on touch drag".into();
    draw(&mut ui,&mut state,Input{pointer:Some([40.,15.]),pointer_kind:PointerKind::Touch,pressed:true,time:0.3,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:Some([40.,165.]),pointer_kind:PointerKind::Touch,time:0.35,..Input::default()});
    let row49_mid=ui.semantics().iter().find(|n|n.label.as_ref().starts_with("Long wrapping row forty-nine")).expect("row 49 visible after drag").bounds;
    assert!(row49_mid.y>0.0 && row49_mid.height>60.0,"row 49 fully inside viewport after drag: {:?}",row49_mid);
    // Continue the same drag another 25px without lifting; anchoring must not have cancelled the touch drag.
    draw(&mut ui,&mut state,Input{pointer:Some([40.,190.]),pointer_kind:PointerKind::Touch,time:0.40,..Input::default()});
    let y49_end=ui.semantics().iter().find(|n|n.label.as_ref().starts_with("Long wrapping row forty-nine")).expect("row 49 visible after continued drag").bounds.y;
    assert!((y49_end-(row49_mid.y+25.0)).abs()<2.0,"touch drag must stay active across height anchoring: mid={}, end={y49_end}",row49_mid.y);
}
#[test]
fn selection_and_controls_follow_stable_ids_across_insertion_and_reordering() {
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.set_list_adapter("workspaces_list",vec!["Alpha".into(),"Beta".into(),"Gamma".into()],Some(vec![100,200,300]),None).unwrap();
    state.set_interactive_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"})).unwrap();
    draw(&mut ui,&mut state,Input{time:0.1,..Input::default()});
    // Select row 1 (Beta, ID 200) and toggle its checkbox.
    let row_beta=ui.semantics().iter().find(|n|n.label.as_ref()=="Beta").unwrap().bounds;
    click(&mut ui,&mut state,row_beta.y+row_beta.height*0.5,0.2);
    assert_eq!(state.list_checked["workspaces_list"],vec![1]);
    let cb_beta=ui.semantics().iter().filter(|n|n.role==Role::Checkbox).nth(1).unwrap().bounds;
    let p=Some([cb_beta.x+cb_beta.width*0.5,cb_beta.y+cb_beta.height*0.5]);
    draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:0.3,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:p,released:true,time:0.31,..Input::default()});
    assert_eq!(state.list_item_control_checked("workspaces_list",200,"row_check"),Some(true));
    assert_eq!(state.list_retained_stats("workspaces_list").2,1);

    // Prepend 50 new items and reorder [Gamma(300), Beta(200), Alpha(100)].
    let mut next_items:Vec<String>=(0..50).map(|i|format!("Inserted {i}")).collect();
    let mut next_ids:Vec<i64>=(1000..1050).collect();
    next_items.extend(["Gamma".into(),"Beta".into(),"Alpha".into()]);
    next_ids.extend([300,200,100]);
    state.set_list_adapter("workspaces_list",next_items,Some(next_ids),None).unwrap();
    assert_eq!(state.list_checked["workspaces_list"],vec![51],"selection must follow stable ID 200 to index 51");
    assert_eq!(state.list_item_control_checked("workspaces_list",200,"row_check"),Some(true));
    assert_eq!(state.list_item_control_checked("workspaces_list",100,"row_check"),Some(false));
    assert_eq!(state.list_item_control_checked("workspaces_list",1000,"row_check"),Some(false));
    assert_eq!(state.list_retained_stats("workspaces_list").2,1,"only the modified item retains control state");
}
#[test]
fn focused_edit_text_and_checkbox_retain_state_when_scrolled_offscreen_and_back() {
    static EDIT_ROW_CHILDREN:&[android_xml::Node]=&[
        android_xml::Node {
            kind:android_xml::Kind::Text,
            id:"row_title",
            width:android_xml::Size::Dp(80.),
            height:android_xml::Size::Wrap,
            weight:0.0,
            ..interactive_row::LAYOUT.children[0]
        },
        android_xml::Node {
            kind:android_xml::Kind::Edit,
            id:"row_note",
            hint:"Note",
            width:android_xml::Size::Dp(120.),
            height:android_xml::Size::Dp(40.),
            weight:0.0,
            ..interactive_row::LAYOUT.children[0]
        },
        android_xml::Node {
            kind:android_xml::Kind::CheckBox,
            id:"row_check",
            width:android_xml::Size::Dp(48.),
            height:android_xml::Size::Dp(40.),
            ..interactive_row::LAYOUT.children[1]
        },
    ];
    static EDIT_ROW:android_xml::Node=android_xml::Node {
        kind:android_xml::Kind::Linear,
        id:"edit_row",
        horizontal:true,
        width:android_xml::Size::Match,
        height:android_xml::Size::Dp(56.),
        children:EDIT_ROW_CHILDREN,
        ..interactive_row::LAYOUT
    };
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    let items:Vec<String>=(0..200).map(|i|format!("Task {i}")).collect();
    let ids:Vec<i64>=(1000..1200).collect();
    state.set_list_adapter("workspaces_list",items,Some(ids),None).unwrap();
    state.set_interactive_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate{row:&EDIT_ROW,text_id:"row_title"})).unwrap();
    draw(&mut ui,&mut state,Input{time:0.1,..Input::default()});
    // Focus item 0's EditText, edit its text, and check item 0's CheckBox.
    let edit_node=ui.semantics().iter().find(|n|n.role==Role::TextField).expect("edit field visible").clone();
    let cb_node=ui.semantics().iter().find(|n|n.role==Role::Checkbox).expect("checkbox visible").clone();
    let pe=Some([edit_node.bounds.x+edit_node.bounds.width*0.5,edit_node.bounds.y+edit_node.bounds.height*0.5]);
    draw(&mut ui,&mut state,Input{pointer:pe,pressed:true,time:0.2,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:pe,released:true,time:0.21,..Input::default()});
    assert_eq!(ui.focused(),Some(edit_node.id),"EditText should be focused after tap");
    state.set_list_item_text("workspaces_list",1000,"row_note",Some("Saved note".into()));
    let pc=Some([cb_node.bounds.x+cb_node.bounds.width*0.5,cb_node.bounds.y+cb_node.bounds.height*0.5]);
    draw(&mut ui,&mut state,Input{pointer:pc,pressed:true,time:0.3,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:pc,released:true,time:0.31,..Input::default()});
    // Re-focus EditText before scrolling offscreen.
    draw(&mut ui,&mut state,Input{pointer:pe,pressed:true,time:0.4,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:pe,released:true,time:0.41,..Input::default()});
    assert_eq!(ui.focused(),Some(edit_node.id));
    assert_eq!(state.list_item_control_checked("workspaces_list",1000,"row_check"),Some(true));
    assert_eq!(state.list_item_text("workspaces_list",1000,"row_note"),Some("Saved note"));

    // Scroll far offscreen (item 0 is no longer built or visible).
    state.offsets.insert("workspaces_list".into(),4000.0);
    draw(&mut ui,&mut state,Input{time:0.5,..Input::default()});
    draw(&mut ui,&mut state,Input{time:0.55,..Input::default()});
    assert!(ui.semantics().iter().all(|n|n.label.as_ref()!="Task 0"),"Task 0 must be virtualized offscreen");
    assert_eq!(ui.focused(),None,"offscreen EditText is not active in focus tree");

    // Scroll back to top: focus, edited text, and checkbox state must all return intact!
    state.offsets.insert("workspaces_list".into(),0.0);
    let cmds=ui.frame(Input{time:0.6,..Input::default()},VIEW,0.,|f|{fixture::LAYOUT.render(f,BOUNDS,&mut state);});
    assert_eq!(ui.focused(),Some(edit_node.id),"focus must be restored when kept-alive item returns onscreen");
    assert_eq!(state.list_item_control_checked("workspaces_list",1000,"row_check"),Some(true));
    assert_eq!(state.list_item_text("workspaces_list",1000,"row_note"),Some("Saved note"));
    assert!(cmds.iter().any(|c|matches!(c,DrawCommand::Text{text,..} if text.as_ref()=="Saved note")));

    // Scroll offscreen again, focus an external button, then scroll back: focus must NOT be stolen.
    state.offsets.insert("workspaces_list".into(),4000.0);
    ui.frame(Input{time:0.7,..Input::default()},VIEW,0.,|f|{
        fixture::LAYOUT.render(f,BOUNDS,&mut state);
        let _=f.target(999_999,Rect{x:0.,y:200.,width:100.,height:20.},"Outside",true,Role::Button);
    });
    ui.frame(Input{pointer:Some([50.,210.]),pressed:true,time:0.75,..Input::default()},VIEW,0.,|f|{
        fixture::LAYOUT.render(f,BOUNDS,&mut state);
        let _=f.target(999_999,Rect{x:0.,y:200.,width:100.,height:20.},"Outside",true,Role::Button);
    });
    assert_eq!(ui.focused(),Some(999_999));
    state.offsets.insert("workspaces_list".into(),0.0);
    ui.frame(Input{time:0.8,..Input::default()},VIEW,0.,|f|{
        fixture::LAYOUT.render(f,BOUNDS,&mut state);
        let _=f.target(999_999,Rect{x:0.,y:200.,width:100.,height:20.},"Outside",true,Role::Button);
    });
    assert_eq!(ui.focused(),Some(999_999),"returning item must not steal focus from another focused widget");
}
#[test]
fn retained_control_rows_and_clones_stay_bounded_as_dataset_grows() {
    for count in [100usize,1_000,10_000] {
        let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
        let items:Vec<String>=(0..count).map(|i|format!("Entry {i}")).collect();
        let ids:Vec<i64>=(0..count as i64).collect();
        state.set_list_adapter("workspaces_list",items,Some(ids),None).unwrap();
        state.set_interactive_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"})).unwrap();
        // Scroll through 50 distinct viewport positions without modifying controls.
        for step in 0..50 {
            state.offsets.insert("workspaces_list".into(),step as f32*80.0);
            draw(&mut ui,&mut state,Input{time:step as f64*0.02,..Input::default()});
        }
        let (_,_,ctrl_rows)=state.list_retained_stats("workspaces_list");
        assert_eq!(ctrl_rows,0,"scrolling untouched rows must retain 0 control states for count={count}");
        assert_eq!(state.list_perf.row_state_clones,0,"reusable scratch state must perform 0 LayoutState clones");
        assert!(state.list_perf.rows_built<400,"rows built stays O(visible), got {} for count={count}",state.list_perf.rows_built);
    }
    // Verify toggling and untoggling releases control state cleanly.
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    state.set_list_adapter("workspaces_list",(0..1_000).map(|i|format!("Row {i}")).collect(),Some((0..1_000).collect()),None).unwrap();
    state.set_interactive_list_item_template("workspaces_list",Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"})).unwrap();
    draw(&mut ui,&mut state,Input{time:0.1,..Input::default()});
    let cb0=ui.semantics().iter().find(|n|n.role==Role::Checkbox).unwrap().bounds;
    let p=Some([cb0.x+cb0.width*0.5,cb0.y+cb0.height*0.5]);
    draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:0.2,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:p,released:true,time:0.21,..Input::default()});
    assert_eq!(state.list_retained_stats("workspaces_list").2,1);
    draw(&mut ui,&mut state,Input{pointer:p,pressed:true,time:0.3,..Input::default()});
    draw(&mut ui,&mut state,Input{pointer:p,released:true,time:0.31,..Input::default()});
    assert_eq!(state.list_retained_stats("workspaces_list").2,0,"untoggling back to default must release retained control entry");
}
#[test]
fn recycler_linear_virtualizes_large_mixed_list_with_bounded_memory() {
    static RV_RULES:&[android_xml::RelativeRule]=&[
        android_xml::RelativeRule { kind:android_xml::RULE_RECYCLER_LAYOUT_EXT, anchor:"linear|v|1|0|0" },
    ];
    static RV_LAYOUT:android_xml::Node=android_xml::Node {
        kind:android_xml::Kind::ListView,
        id:"rv_large",
        relative_rules:RV_RULES,
        ..fixture::LAYOUT
    };
    let mut ui=Ui::default();let mut state=android_xml::LayoutState::default();
    let items:Vec<String>=(0..10_000).map(|i|if i%3==0 {format!("Item {i} with longer wrapped subtitle content")} else {format!("Item {i}")}).collect();
    state.set_list_adapter("rv_large",items,Some((0..10_000).collect()),None).unwrap();
    state.set_interactive_list_item_template("rv_large",Some(android_xml::ListItemTemplate{row:&interactive_row::LAYOUT,text_id:"row_title"})).unwrap();
    ui.frame(Input{time:0.1,..Input::default()},VIEW,0.,|f|{RV_LAYOUT.render(f,BOUNDS,&mut state);});
    assert!(state.list_perf.rows_measured<15,"cold RecyclerView must measure only visible rows, got {}",state.list_perf.rows_measured);
    assert!(state.list_perf.rows_built<15,"cold RecyclerView must build only visible rows, got {}",state.list_perf.rows_built);
    assert_eq!(state.list_perf.row_state_clones,0);
    assert_eq!(state.list_retained_stats("rv_large").2,0);
    state.reset_list_perf();
    ui.frame(Input{time:0.2,..Input::default()},VIEW,0.,|f|{RV_LAYOUT.render(f,BOUNDS,&mut state);});
    assert_eq!(state.list_perf.rows_measured,0,"warm RecyclerView frame must perform 0 remeasurements");
    assert!(state.list_perf.measure_cache_hits>0);
    assert_eq!(state.list_perf.row_state_clones,0);
}
