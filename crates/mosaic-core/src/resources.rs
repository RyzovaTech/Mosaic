//! Conservative scheduling policy. A hidden native session is still alive;
//! only cooperative polling is reduced. Never unload or suspend dirty editors.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Activity{Starting,Visible,Background}
impl Activity{
    pub fn label(self)->&'static str{match self{Self::Starting=>"starting",Self::Visible=>"visible",Self::Background=>"background"}}
}
pub fn activity(ready:bool,visible:bool)->Activity{
    if !ready{Activity::Starting}else if visible{Activity::Visible}else{Activity::Background}
}
/// Preserve fast startup, pending native commands, link updates, drag and split.
pub fn host_poll_ms(urgent:bool,has_visible:bool,low_resource:bool)->u64{
    if urgent{40}else if has_visible&&!low_resource{40}else if has_visible{80}else if low_resource{250}else{160}
}
/// Only the wrapper's requested repaint cadence, not a GPU/engine throttle.
pub fn peer_poll_ms(role:Activity,low_resource:bool)->u64{
    match role{Activity::Starting|Activity::Visible=>40,Activity::Background=>if low_resource{250}else{160}}
}
pub fn parse_rss_kib(status:&str)->Option<u64>{
    let line=status.lines().find(|l|l.starts_with("VmRSS:"))?;
    let mut f=line.split_whitespace();f.next()?;
    let value=f.next()?.parse().ok()?;
    if f.next()!=Some("kB")||f.next().is_some(){return None;}Some(value)
}
#[cfg(test)]
mod tests{
    use super::*;
    #[test]fn never_slow_urgent_or_starting(){
        for low in [false,true]{for visible in [false,true]{
            assert_eq!(host_poll_ms(true,visible,low),40);
            assert_eq!(peer_poll_ms(Activity::Starting,low),40);
            assert_eq!(peer_poll_ms(Activity::Visible,low),40);
        }}
        assert_eq!(activity(false,false),Activity::Starting);
        assert_eq!(activity(true,false),Activity::Background);
        assert!(host_poll_ms(false,false,true)>host_poll_ms(false,false,false));
        assert!(peer_poll_ms(Activity::Background,true)>40);
    }
    #[test]fn strict_rss_parser(){
        assert_eq!(parse_rss_kib("Name:\tx\nVmRSS:\t1234 kB\n"),Some(1234));
        assert_eq!(parse_rss_kib("VmRSS: nope kB"),None);
        assert_eq!(parse_rss_kib("VmRSS: 42 MB"),None);
        assert_eq!(parse_rss_kib(""),None);
    }
}
