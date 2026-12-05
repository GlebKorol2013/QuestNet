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
}
