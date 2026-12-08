use std::process::ExitCode;
fn main()->ExitCode{
 let mut args=std::env::args().skip(1);
 let direction=args.next();
 if direction.as_deref()==Some("--update-self-test"){
  let expected=args.next();
  if expected.as_deref()!=Some(env!("CARGO_PKG_VERSION")) || args.next().is_some(){return ExitCode::from(1);}
  if ko_eng_core::to_korean("dkssudgktpdy")!="안녕하세요" || ko_eng_core::to_english("안녕하세요")!="dkssudgktpdy"{return ExitCode::from(1);}
  return ExitCode::SUCCESS;
 }
 if direction.as_deref()==Some("--version"){println!("ko-eng {}",env!("CARGO_PKG_VERSION"));return ExitCode::SUCCESS;}
 let text=args.collect::<Vec<_>>().join(" ");
 match direction.as_deref(){
  Some("ko")=>println!("{}",ko_eng_core::to_korean(&text)),
  Some("en")=>println!("{}",ko_eng_core::to_english(&text)),
  _=>{eprintln!("Usage: ko-eng <ko|en> <text>\n       ko-eng --version");return ExitCode::from(2);}
 }
 ExitCode::SUCCESS
}
