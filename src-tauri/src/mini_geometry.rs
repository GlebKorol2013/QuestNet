//! Pure geometry for moving/resizing the mini-player, in physical pixels.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rect { pub x:i64, pub y:i64, pub w:i64, pub h:i64 }

pub fn adjusted(rect:Rect, mode:&str, dx:i64, dy:i64, min:(i64,i64), max:(i64,i64))->Rect {
    if mode=="drag" { return Rect {x:rect.x+dx,y:rect.y+dy,..rect}; }
    let edge=mode.strip_prefix("resize-").unwrap_or("");
    let w=(rect.w+if edge.contains('e'){dx}else if edge.contains('w'){-dx}else{0}).clamp(min.0,max.0);
    let h=(rect.h+if edge.contains('s'){dy}else if edge.contains('n'){-dy}else{0}).clamp(min.1,max.1);
    Rect {x:rect.x+if edge.contains('w'){rect.w-w}else{0},y:rect.y+if edge.contains('n'){rect.h-h}else{0},w,h}
}

/// Proportional resize: any edge or corner scales width and height together
/// (aspect = width / height of the window when the drag started).
pub fn adjusted_aspect(rect:Rect, mode:&str, dx:i64, dy:i64, min:(i64,i64), max:(i64,i64), aspect:f64)->Rect {
    if mode=="drag" || !(aspect.is_finite() && aspect>0.05 && aspect<20.0) { return adjusted(rect,mode,dx,dy,min,max); }
    let edge=mode.strip_prefix("resize-").unwrap_or("");
    let horizontal=edge.contains('e')||edge.contains('w');
    let vertical=edge.contains('n')||edge.contains('s');
    let w_from_x=rect.w+if edge.contains('e'){dx}else if edge.contains('w'){-dx}else{0};
    let h_from_y=rect.h+if edge.contains('s'){dy}else if edge.contains('n'){-dy}else{0};
    let w_from_y=(h_from_y as f64*aspect).round() as i64;
    let raw=if horizontal&&vertical{ if (w_from_x-rect.w).abs()>=(w_from_y-rect.w).abs(){w_from_x}else{w_from_y} } else if horizontal{w_from_x} else if vertical{w_from_y} else {rect.w};
    let min_w=min.0.max((min.1 as f64*aspect).ceil() as i64);
    let max_w=max.0.min((max.1 as f64*aspect).floor() as i64).max(min_w);
    let w=raw.clamp(min_w,max_w);
    let h=((w as f64)/aspect).round() as i64;
    Rect{x:rect.x+if edge.contains('w'){rect.w-w}else{0},y:rect.y+if edge.contains('n'){rect.h-h}else{0},w,h}
}

/// Re-shape the window for a video of the given aspect, keeping roughly the same area
/// and the same centre, inside the work area.
pub fn fit_aspect(rect:Rect, aspect:f64, min:(i64,i64), area:Rect)->Rect {
    if !(aspect.is_finite() && aspect>0.05 && aspect<20.0) { return rect; }
    let cur=rect.w as f64/rect.h as f64;
    if (cur/aspect-1.0).abs()<0.03 { return rect; }
    let target=(rect.w*rect.h) as f64;
    let mut w=(target*aspect).sqrt();let mut h=w/aspect;
    let max_w=(area.w as f64).max(min.0 as f64);let max_h=(area.h as f64).max(min.1 as f64);
    let down=(max_w/w).min(max_h/h).min(1.0);w*=down;h*=down;
    let up=((min.0 as f64)/w).max((min.1 as f64)/h).max(1.0);
    if up>1.0 { w*=up;h*=up; let fix=(max_w/w).min(max_h/h).min(1.0);w*=fix;h*=fix; }
    let (w,h)=(w.round() as i64,h.round() as i64);
    let cx=rect.x+rect.w/2;let cy=rect.y+rect.h/2;
    Rect{x:(cx-w/2).clamp(area.x,(area.x+area.w-w).max(area.x)),y:(cy-h/2).clamp(area.y,(area.y+area.h-h).max(area.y)),w,h}
}

/// Restore only to a connected monitor; clamp geometry to its work area.
pub fn place(saved:Option<Rect>,areas:&[Rect],default:Rect)->Rect {
 if areas.is_empty(){return saved.unwrap_or(default)}
 let desired=saved.unwrap_or(default);
 let area=areas.iter().find(|a|desired.x < a.x+a.w && desired.x+desired.w > a.x && desired.y < a.y+a.h && desired.y+desired.h > a.y).unwrap_or(&areas[0]);
 let w=desired.w.max(240).min(area.w.max(240));let h=desired.h.max(150).min(area.h.max(150));
 Rect{x:desired.x.clamp(area.x,(area.x+area.w-w).max(area.x)),y:desired.y.clamp(area.y,(area.y+area.h-h).max(area.y)),w,h}
}

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn remembered_and_disconnected_monitors(){let area=Rect{x:0,y:0,w:1920,h:1040};let d=Rect{x:12,y:12,w:480,h:300};let saved=Rect{x:1200,y:400,w:600,h:350};assert_eq!(place(Some(saved),&[area],d),saved);assert_eq!(place(Some(Rect{x:3000,y:2000,..saved}),&[area],d),Rect{x:1320,y:690,..saved});assert_eq!(place(None,&[area],d),d);}
 #[test] fn move_without_resize(){let r=Rect{x:100,y:200,w:480,h:300};assert_eq!(adjusted(r,"drag",30,-40,(240,150),(8192,8192)),Rect{x:130,y:160,..r});}
 #[test] fn resize_each_edge_and_corner(){let r=Rect{x:100,y:200,w:480,h:300};let min=(240,150);let max=(8192,8192);
  let cases=[("resize-n",Rect{x:100,y:220,w:480,h:280}),("resize-s",Rect{x:100,y:200,w:480,h:320}),("resize-e",Rect{x:100,y:200,w:510,h:300}),("resize-w",Rect{x:130,y:200,w:450,h:300}),("resize-ne",Rect{x:100,y:220,w:510,h:280}),("resize-nw",Rect{x:130,y:220,w:450,h:280}),("resize-se",Rect{x:100,y:200,w:510,h:320}),("resize-sw",Rect{x:130,y:200,w:450,h:320})];
  for (edge,expected) in cases {assert_eq!(adjusted(r,edge,30,20,min,max),expected,"{edge}");}
 }
 #[test] fn clamp_keeps_opposite_edges_fixed(){let r=Rect{x:100,y:200,w:480,h:300};assert_eq!(adjusted(r,"resize-nw",999,999,(240,150),(8192,8192)),Rect{x:340,y:350,w:240,h:150});}

 #[test] fn proportional_resize_keeps_aspect(){let r=Rect{x:100,y:200,w:480,h:300};let min=(240,150);let max=(8192,8192);
  for edge in ["resize-n","resize-s","resize-e","resize-w","resize-ne","resize-nw","resize-se","resize-sw"]{for (dx,dy) in [(30,20),(-40,25),(60,-70)]{let n=adjusted_aspect(r,edge,dx,dy,min,max,1.6);assert!((n.w as f64/n.h as f64-1.6).abs()<0.02,"{edge} {dx} {dy} {:?}",n);}}
  assert_eq!(adjusted_aspect(r,"resize-e",32,0,min,max,1.6),Rect{x:100,y:200,w:512,h:320});
  assert_eq!(adjusted_aspect(r,"resize-nw",-32,0,min,max,1.6),Rect{x:68,y:180,w:512,h:320});
  let small=adjusted_aspect(r,"resize-se",-999,-999,min,max,1.6);assert!(small.w>=240&&small.h>=150);}
 #[test] fn vertical_video_reshapes_window(){let area=Rect{x:0,y:0,w:1920,h:1040};let r=Rect{x:100,y:100,w:480,h:300};let v=fit_aspect(r,9.0/16.0,(240,150),area);assert!(v.h>v.w);assert!((v.w as f64/v.h as f64-0.5625).abs()<0.01);assert!(v.w>=240&&v.h>=150);assert!(v.y>=0&&v.y+v.h<=1040);assert_eq!(fit_aspect(r,1.6,(240,150),area),r);}
}
