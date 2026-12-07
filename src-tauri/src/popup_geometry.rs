//! Convert a click in the shell's CSS viewport into a physical screen position,
//! and keep a window of a given size inside a monitor's work area.
pub fn position(origin:(i32,i32),size:(u32,u32),anchor:(f64,f64),viewport:(f64,f64))->Option<(i32,i32)> {
 let (x,y)=anchor; let (width,height)=viewport;
 if ![x,y,width,height].iter().all(|v|v.is_finite()) || width<1.0 || height<1.0 || x<0.0 || y<0.0 || x>width || y>height {return None}
 let x=(x*f64::from(size.0)/width).round()+f64::from(origin.0);
 let y=(y*f64::from(size.1)/height).round()+f64::from(origin.1);
 if x<i32::MIN as f64 || x>i32::MAX as f64 || y<i32::MIN as f64 || y>i32::MAX as f64 {return None}
 Some((x as i32,y as i32))
}
/// `work` = (left, top, right, bottom). The window is moved, never resized,
/// unless it is larger than the area (then it is pinned to the top-left corner).
pub fn clamp(pos:(i32,i32),size:(i32,i32),work:(i32,i32,i32,i32))->(i32,i32){
 let (l,t,r,b)=work;
 let x=pos.0.min(r.saturating_sub(size.0)).max(l);
 let y=pos.1.min(b.saturating_sub(size.1)).max(t);
 (x,y)
}
/// Work area (without the taskbar) of the monitor nearest to the point.
#[cfg(windows)]
pub fn work_area(point:(i32,i32))->Option<(i32,i32,i32,i32)>{
 use windows_sys::Win32::Foundation::POINT;
 use windows_sys::Win32::Graphics::Gdi::{GetMonitorInfoW,MonitorFromPoint,MONITORINFO,MONITOR_DEFAULTTONEAREST};
 unsafe{
  let monitor=MonitorFromPoint(POINT{x:point.0,y:point.1},MONITOR_DEFAULTTONEAREST);
  if monitor.is_null(){return None}
  let mut info:MONITORINFO=std::mem::zeroed();info.cbSize=std::mem::size_of::<MONITORINFO>() as u32;
  if GetMonitorInfoW(monitor,&mut info)==0{return None}
  Some((info.rcWork.left,info.rcWork.top,info.rcWork.right,info.rcWork.bottom))
 }
}
#[cfg(test)] mod tests {
 use super::*;
 #[test] fn css_click_is_converted_without_offsets_or_clamping(){
  assert_eq!(position((100,50),(1600,1200),(400.0,300.0),(800.0,600.0)),Some((900,650)));
  assert_eq!(position((-1920,-100),(1920,1080),(1919.0,1079.0),(1920.0,1080.0)),Some((-1,979)));
 }
 #[test] fn rejects_invalid_anchor(){
  assert_eq!(position((0,0),(100,100),(f64::NAN,0.0),(100.0,100.0)),None);
  assert_eq!(position((0,0),(100,100),(101.0,0.0),(100.0,100.0)),None);
  assert_eq!(position((0,0),(100,100),(0.0,0.0),(0.0,100.0)),None);
  assert_eq!(position((i32::MAX,0),(100,100),(100.0,0.0),(100.0,100.0)),None);
 }
 #[test] fn popup_stays_inside_work_area(){
  let work=(0,0,1920,1040);
  assert_eq!(clamp((100,60),(360,550),work),(100,60));
  assert_eq!(clamp((1800,60),(360,550),work),(1560,60));      // too far right
  assert_eq!(clamp((100,800),(360,550),work),(100,490));      // too low
  assert_eq!(clamp((-50,-20),(360,550),work),(0,0));
  // second monitor on the left with negative coordinates
  assert_eq!(clamp((-300,10),(360,550),(-1920,0,0,1040)),(-360,10));
  assert_eq!(clamp((5,5),(5000,5000),work),(0,0));            // larger than the screen
 }
}
