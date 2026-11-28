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

#[cfg(test)]
mod tests {
 use super::*;
 #[test] fn move_without_resize(){let r=Rect{x:100,y:200,w:480,h:300};assert_eq!(adjusted(r,"drag",30,-40,(240,150),(8192,8192)),Rect{x:130,y:160,..r});}
 #[test] fn resize_each_edge_and_corner(){let r=Rect{x:100,y:200,w:480,h:300};let min=(240,150);let max=(8192,8192);
  let cases=[("resize-n",Rect{x:100,y:220,w:480,h:280}),("resize-s",Rect{x:100,y:200,w:480,h:320}),("resize-e",Rect{x:100,y:200,w:510,h:300}),("resize-w",Rect{x:130,y:200,w:450,h:300}),("resize-ne",Rect{x:100,y:220,w:510,h:280}),("resize-nw",Rect{x:130,y:220,w:450,h:280}),("resize-se",Rect{x:100,y:200,w:510,h:320}),("resize-sw",Rect{x:130,y:200,w:450,h:320})];
  for (edge,expected) in cases {assert_eq!(adjusted(r,edge,30,20,min,max),expected,"{edge}");}
 }
 #[test] fn clamp_keeps_opposite_edges_fixed(){let r=Rect{x:100,y:200,w:480,h:300};assert_eq!(adjusted(r,"resize-nw",999,999,(240,150),(8192,8192)),Rect{x:340,y:350,w:240,h:150});}
}
