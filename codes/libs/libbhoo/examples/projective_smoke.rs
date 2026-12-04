//! Native perspective renderer smoke fixture.
use bhoo::{Color, Frame, Image, ImageFit, Rect, projective::ProjectiveTransform, window::{self, FrameAction, WindowOptions}};

fn deep_clips(frame: &mut Frame<'_>, depth: usize) {
    if depth == 0 {
        frame.paint_rect(Rect{x:0.0,y:0.0,width:100.0,height:100.0},0.0,Color(128,0,255,255));
        return;
    }
    frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
        frame.push_transform([50.0,50.0],[0.0;2],[1.0;2],0.1);
        deep_clips(frame,depth-1);
        frame.pop_transform();
    });
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let mut frames = 0;
    let pixels = (0..128).flat_map(|index| if index % 16 < 8 { [255, 0, 0, 255] } else { [0, 0, 255, 255] }).collect();
    let image = Image::rgba(16, 8, pixels).unwrap();
    window::run(WindowOptions { title: "Bhoo projective smoke".into(), size: [1050, 360],
        capture: std::env::var_os("BHOO_CAPTURE").map(Into::into), ..WindowOptions::default() }, move |frame| {
        frames += 1;
        frame.push_projective([[1.0, 0.0, 20.0], [0.0, 1.0, 20.0], [0.005, 0.0, 1.0]]);
        frame.paint_rect(Rect { x: 0.0, y: 0.0, width: 50.0, height: 100.0 }, 0.0, Color(255, 0, 0, 255));
        frame.paint_rect(Rect { x: 50.0, y: 0.0, width: 50.0, height: 100.0 }, 0.0, Color(0, 0, 255, 255));
        frame.paint_image(Rect { x: 0.0, y: 100.0, width: 100.0, height: 50.0 }, &image, ImageFit::Cover, 0.0);
        frame.pop_transform();
        // A camera rotation around the view center should narrow the rectangle
        // and change the depth of its two sides.
        let camera = ProjectiveTransform::camera_view([210.0, 70.0], [0.0; 2], [1.0; 2],
            [0.0, 60.0, 0.0], 576.0).unwrap();
        frame.push_projective(camera.coefficients().map(|row| row.map(|v| v as f32)));
        frame.paint_rect(Rect { x: 160.0, y: 20.0, width: 100.0, height: 100.0 }, 0.0, Color(0, 255, 0, 255));
        frame.pop_transform();
        frame.paint_rect(Rect { x: 290.0, y: 0.0, width: 150.0, height: 160.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[2.5,0.0,300.0],[0.1,1.0,20.0],[0.005,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_transform([0.0;2],[0.0,10.0],[1.0;2],0.0);
            frame.paint_rect(Rect{x:0.0,y:-10.0,width:100.0,height:150.0},0.0,Color(255,255,0,255));
            frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 445.0, y: 0.0, width: 150.0, height: 160.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[3.25,0.0,450.0],[0.1,1.0,20.0],[0.005,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_transform([50.0,50.0],[0.0;2],[1.0;2],std::f32::consts::FRAC_PI_2);
            frame.paint_rect(Rect{x:0.0,y:0.0,width:150.0,height:100.0},0.0,Color(0,255,255,255));
            frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 595.0, y: 0.0, width: 150.0, height: 160.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[4.0,0.0,600.0],[0.1,1.0,20.0],[0.005,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_transform([50.0,50.0],[0.0;2],[1.0;2],std::f32::consts::FRAC_PI_4);
            frame.paint_rect(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.0,Color(255,0,255,255));
            frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 745.0, y: 0.0, width: 300.0, height: 180.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[-14.0,0.0,750.0],[-0.4,1.0,20.0],[-0.02,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_transform([50.0,50.0],[0.0;2],[1.0;2],std::f32::consts::FRAC_PI_4);
            frame.paint_rect(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.0,Color(255,128,0,255));
            frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 0.0, y: 180.0, width: 150.0, height: 170.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[1.1,0.0,20.0],[1.0,1.0,200.0],[0.005,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_transform([50.0,50.0],[0.0;2],[1.0;2],std::f32::consts::FRAC_PI_4);
            frame.push_layer(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.5);
            frame.paint_rect(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.0,Color(255,0,0,255));
            frame.paint_rect(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.0,Color(0,0,255,255));
            frame.pop_layer();frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 150.0, y: 180.0, width: 150.0, height: 170.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[1.85,0.0,170.0],[1.0,1.0,200.0],[0.005,0.0,1.0]]);
        frame.within(Rect{x:0.0,y:0.0,width:100.0,height:100.0},|frame| {
            frame.push_projective([[1.0,0.0,0.0],[0.0,1.0,0.0],[0.002,0.0,1.0]]);
            frame.paint_rect(Rect{x:-100.0,y:-100.0,width:300.0,height:300.0},0.0,Color(0,128,255,255));
            frame.pop_transform();
        });
        frame.pop_transform();
        frame.paint_rect(Rect { x: 300.0, y: 180.0, width: 150.0, height: 170.0 }, 0.0, Color(255,255,255,255));
        frame.push_projective([[2.6,0.0,320.0],[1.0,1.0,200.0],[0.005,0.0,1.0]]);
        deep_clips(frame,63);
        frame.pop_transform();
        if frames >= 4 { FrameAction::Exit } else { FrameAction::Redraw }
    })
}
