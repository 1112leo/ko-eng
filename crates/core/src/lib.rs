//! Korean Dubeolsik <-> English QWERTY conversion without dependencies.
const LOWER: [char; 26] = ['ㅁ','ㅠ','ㅊ','ㅇ','ㄷ','ㄹ','ㅎ','ㅗ','ㅑ','ㅓ','ㅏ','ㅣ','ㅡ','ㅜ','ㅐ','ㅔ','ㅂ','ㄱ','ㄴ','ㅅ','ㅕ','ㅍ','ㅈ','ㅌ','ㅛ','ㅋ'];
const L: [char; 19] = ['ㄱ','ㄲ','ㄴ','ㄷ','ㄸ','ㄹ','ㅁ','ㅂ','ㅃ','ㅅ','ㅆ','ㅇ','ㅈ','ㅉ','ㅊ','ㅋ','ㅌ','ㅍ','ㅎ'];
const V: [char; 21] = ['ㅏ','ㅐ','ㅑ','ㅒ','ㅓ','ㅔ','ㅕ','ㅖ','ㅗ','ㅘ','ㅙ','ㅚ','ㅛ','ㅜ','ㅝ','ㅞ','ㅟ','ㅠ','ㅡ','ㅢ','ㅣ'];
const T: [char; 28] = ['\0','ㄱ','ㄲ','ㄳ','ㄴ','ㄵ','ㄶ','ㄷ','ㄹ','ㄺ','ㄻ','ㄼ','ㄽ','ㄾ','ㄿ','ㅀ','ㅁ','ㅂ','ㅄ','ㅅ','ㅆ','ㅇ','ㅈ','ㅊ','ㅋ','ㅌ','ㅍ','ㅎ'];
const PAIRS: [(char,char,char);18] = [
 ('ㅗ','ㅏ','ㅘ'),('ㅗ','ㅐ','ㅙ'),('ㅗ','ㅣ','ㅚ'),('ㅜ','ㅓ','ㅝ'),('ㅜ','ㅔ','ㅞ'),('ㅜ','ㅣ','ㅟ'),('ㅡ','ㅣ','ㅢ'),
 ('ㄱ','ㅅ','ㄳ'),('ㄴ','ㅈ','ㄵ'),('ㄴ','ㅎ','ㄶ'),('ㄹ','ㄱ','ㄺ'),('ㄹ','ㅁ','ㄻ'),('ㄹ','ㅂ','ㄼ'),('ㄹ','ㅅ','ㄽ'),('ㄹ','ㅌ','ㄾ'),('ㄹ','ㅍ','ㄿ'),('ㄹ','ㅎ','ㅀ'),('ㅂ','ㅅ','ㅄ')
];
fn join(a: char,b: char)->Option<char>{ PAIRS.iter().find(|p|p.0==a&&p.1==b).map(|p|p.2) }
fn split(c:char)->Option<(char,char)>{ PAIRS.iter().find(|p|p.2==c).map(|p|(p.0,p.1)) }
fn map_key(c:char)->Option<char>{
 match c {
  'R'=>Some('ㄲ'),'E'=>Some('ㄸ'),'Q'=>Some('ㅃ'),'T'=>Some('ㅆ'),'W'=>Some('ㅉ'),'O'=>Some('ㅒ'),'P'=>Some('ㅖ'),
  'a'..='z' | 'A'..='Z'=>Some(LOWER[(c.to_ascii_lowercase() as u8-b'a') as usize]),
  _=>None,
 }
}
#[derive(Default)]
struct S { l:Option<char>, v:Option<char>, t:Option<char> }
impl S {
 fn flush(&mut self,out:&mut String){
  if let (Some(l),Some(v))=(self.l,self.v){
   let a=L.iter().position(|x|*x==l).unwrap();
   let b=V.iter().position(|x|*x==v).unwrap();
   let c=T.iter().position(|x|Some(*x)==self.t).unwrap_or(0);
   out.push(char::from_u32(0xac00+(a*588+b*28+c) as u32).unwrap());
  }else{out.extend([self.l,self.v,self.t].into_iter().flatten());}
  *self=Self::default();
 }
 fn push(&mut self,j:char,out:&mut String){
  if V.contains(&j){
   if let Some(t)=self.t.take(){
    let (old,next)=split(t).map_or((None,t),|(a,b)|(Some(a),b));
    self.t=old; self.flush(out); self.l=Some(next); self.v=Some(j);
   }else if let Some(v)=self.v{
    if let Some(m)=join(v,j){self.v=Some(m);}else{self.flush(out);self.v=Some(j);}
   }else{self.v=Some(j);}
  }else if L.contains(&j){
   if self.l.is_some()&&self.v.is_some()&&T.contains(&j){
    if let Some(t)=self.t{
     if let Some(m)=join(t,j){self.t=Some(m);return;}
    }else{self.t=Some(j);return;}
   }
   self.flush(out);self.l=Some(j);
  }else{self.flush(out);out.push(j);}
 }
}
/// Convert ASCII keyboard input, preserving non-ASCII text and punctuation.
pub fn to_korean(input:&str)->String{
 let mut out=String::with_capacity(input.len());
 let mut state=S::default();
 for c in input.chars(){if let Some(j)=map_key(c){state.push(j,&mut out);}else{state.flush(&mut out);out.push(c);}}
 state.flush(&mut out);out
}
fn key_for(j:char,out:&mut String){
 if let Some((a,b))=split(j){key_for(a,out);key_for(b,out);}
 else{out.push(match j {'ㄱ'=>'r','ㄲ'=>'R','ㄴ'=>'s','ㄷ'=>'e','ㄸ'=>'E','ㄹ'=>'f','ㅁ'=>'a','ㅂ'=>'q','ㅃ'=>'Q','ㅅ'=>'t','ㅆ'=>'T','ㅇ'=>'d','ㅈ'=>'w','ㅉ'=>'W','ㅊ'=>'c','ㅋ'=>'z','ㅌ'=>'x','ㅍ'=>'v','ㅎ'=>'g','ㅏ'=>'k','ㅐ'=>'o','ㅑ'=>'i','ㅒ'=>'O','ㅓ'=>'j','ㅔ'=>'p','ㅕ'=>'u','ㅖ'=>'P','ㅗ'=>'h','ㅛ'=>'y','ㅜ'=>'n','ㅠ'=>'b','ㅡ'=>'m','ㅣ'=>'l', _=>j });}
}
/// Decompose modern Hangul syllables and compatibility jamo to QWERTY.
pub fn to_english(input:&str)->String{
 let mut out=String::with_capacity(input.len());
 for c in input.chars(){
  let n=c as u32;
  if (0xac00..=0xd7a3).contains(&n){
   let i=(n-0xac00) as usize;
   key_for(L[i/588],&mut out);key_for(V[(i%588)/28],&mut out);
   if i%28!=0{key_for(T[i%28],&mut out);}
  }else{key_for(c,&mut out);}
 }
 out
}
#[cfg(test)]
mod tests{
 use super::*;
 #[test]fn examples(){
  for (en,ko) in [("dkssudgktpdy","안녕하세요"),("rkatkgkqslek","감사합니다"),("gkrry","학교"),("Rnjf","꿜"),("rkqtdl","값이"),("dkswk","안자"),("rhk","과"),("dml","의"),("dkssud, gkrry!","안녕, 학교!")]{assert_eq!(to_korean(en),ko);assert_eq!(to_english(ko),en);}
  assert_eq!(to_english("ㅗ디ㅣㅐ"),"hello");assert_eq!(to_korean("hello"),"ㅗ디ㅣㅐ");
  assert_eq!(to_korean("🙂 123"),"🙂 123");
 }
 #[test]fn all_ascii_keys_match_reference(){
  let keys="rRseEfaqQtTdwWczxvgkoiOjpuPhynbml";
  let jamo="ㄱㄲㄴㄷㄸㄹㅁㅂㅃㅅㅆㅇㅈㅉㅊㅋㅌㅍㅎㅏㅐㅑㅒㅓㅔㅕㅖㅗㅛㅜㅠㅡㅣ";
  for byte in 0u8..=127 {
   let c=byte as char;
   let expected=keys.chars().zip(jamo.chars()).find(|p|p.0==c)
      .or_else(||keys.chars().zip(jamo.chars()).find(|p|p.0==c.to_ascii_lowercase())).map(|p|p.1);
   assert_eq!(map_key(c),expected);
  }
  for (k,j) in keys.chars().zip(jamo.chars()){assert_eq!(to_english(&j.to_string()),k.to_string());}
 }
 #[test]fn modern_syllables_roundtrip(){
  for i in 0xac00..=0xd7a3{let s=char::from_u32(i).unwrap().to_string();assert_eq!(to_korean(&to_english(&s)),s);}
 }
}
