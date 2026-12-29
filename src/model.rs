use std::collections::{BTreeMap, BTreeSet};

pub type Set = BTreeSet<String>;
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Apk {
    pub package: Option<String>,
    pub sha256: Option<String>,
    pub code: Option<u64>,
    pub min_sdk: Option<u32>,
    pub target_sdk: Option<u32>,
    pub abis: Set,
    pub permissions: Set,
    pub features: Set,
    pub split_unclear: bool,
    pub badging_ok: bool,
    pub signers: Option<Set>,
    pub signature_error: Option<&'static str>,
}

fn ascii_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 240 && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.'|b'_'|b'$'))
}
fn abi_id(s: &str) -> bool {
    !s.is_empty() && s.len() <= 40 && s.bytes().all(|c| c.is_ascii_alphanumeric() || matches!(c,b'_'|b'-'))
}
fn attributes(mut s: &str) -> Option<BTreeMap<&str,&str>> {
    let mut out = BTreeMap::new();
    while !s.trim_start().is_empty() {
        s = s.trim_start();
        let eq = s.find("='")?;
        let key = &s[..eq];
        if key.is_empty() || !key.bytes().all(|c| c.is_ascii_alphanumeric() || c==b'-' || c==b'_') { return None; }
        let rest = &s[eq+2..];
        // AAPT emits quoted fields. A quote inside a value is untrusted: only
        // close at end or a whitespace boundary preceding another attr.
        let end = rest.find('\'')?;
        let val = &rest[..end];
        s = &rest[end+1..];
        if !s.is_empty() && !s.starts_with(' ') { return None; }
        if out.insert(key,val).is_some() { return None; }
    }
    Some(out)
}
fn quoted(s: &str) -> Option<&str> {
    let t=s.strip_prefix('\'')?.strip_suffix('\'')?;
    if t.contains('\'') || t.chars().any(|c| c.is_control()) { None } else { Some(t) }
}
fn number(s:&str)->Option<u32> {
    let n: u32 = s.parse().ok()?;
    (n > 0 && n <= 10_000).then_some(n)
}
pub fn parse_badging(s:&str)->Result<Apk,&'static str> {
    let mut a=Apk::default();
    let (mut package_seen,mut min_seen,mut target_seen,mut abi_seen)=(false,false,false,false);
    for line in s.lines() {
        let line=line.trim_end_matches('\r').trim_start();
        if let Some(rest)=line.strip_prefix("package: ") {
            if package_seen {return Err("duplicate-package");} package_seen=true;
            let fields=attributes(rest).ok_or("package-grammar")?;
            let pkg=*fields.get("name").ok_or("package-name")?;
            if !ascii_id(pkg) {return Err("package-name");}
            a.package=Some(pkg.to_string());
            a.code=fields.get("versionCode").and_then(|v|v.parse().ok());
            if a.code.is_none() {return Err("version-code");}
            // versionCodeMajor shifts versionCode into high 32 bits.
            if let Some(major)=fields.get("versionCodeMajor") {
                let hi:u32=major.parse().map_err(|_|"version-major")?;
                let lo:u32=a.code.unwrap().try_into().map_err(|_|"version-code")?;
                a.code=Some((u64::from(hi)<<32)|u64::from(lo));
            }
            if fields.get("split").is_some_and(|v|!v.is_empty()) || fields.get("splitName").is_some_and(|v|!v.is_empty()) {a.split_unclear=true;}
        } else if let Some(v)=line.strip_prefix("sdkVersion:").or_else(||line.strip_prefix("minSdkVersion:")) {
            if min_seen {return Err("duplicate-sdk");} min_seen=true;
            a.min_sdk=quoted(v).and_then(number);
        } else if let Some(v)=line.strip_prefix("targetSdkVersion:") {
            if target_seen {return Err("duplicate-target");} target_seen=true;
            a.target_sdk=quoted(v).and_then(number);
        } else if let Some(v)=line.strip_prefix("native-code:") {
            if abi_seen {return Err("duplicate-abi");} abi_seen=true;
            let list=v.split_whitespace().map(|x|quoted(x).filter(|x|abi_id(x)).ok_or("abi"));
            for abi in list {a.abis.insert(abi?.to_string());}
            if a.abis.is_empty() {return Err("empty-abi");}
        } else if line.starts_with("uses-permission:") || line.starts_with("uses-permission-sdk-") {
            let rest=line.split_once(':').ok_or("permission")?.1;
            let fields=attributes(rest).ok_or("permission-grammar")?;
            let name=*fields.get("name").ok_or("permission-name")?;
            if !ascii_id(name) {return Err("permission-name");}
            a.permissions.insert(name.to_string());
        } else if line.starts_with("uses-feature:") || line.starts_with("uses-implied-feature:") {
            let fields=attributes(line.split_once(':').ok_or("feature")?.1).ok_or("feature-grammar")?;
            let name=*fields.get("name").ok_or("feature-name")?;
            if !ascii_id(name) {return Err("feature-name");}
            a.features.insert(name.to_string());
        } else if line.starts_with("uses-split:") || line.starts_with("split:") || line.starts_with("is-split-required:") || line.starts_with("uses-split-required:") {
            a.split_unclear=true;
        }
    }
    if !package_seen {return Err("missing-package");}
    if a.min_sdk.zip(a.target_sdk).is_some_and(|(m,t)|m>t) {return Err("sdk-order");}
    a.badging_ok=true;
    Ok(a)
}
pub fn parse_signers(s:&str)->Result<Set,&'static str>{
    let mut by_num=BTreeMap::new();
    for line in s.lines(){
        let line=line.trim_end_matches('\r');
        if let Some(rest)=line.strip_prefix("Signer #"){
            if let Some((num,val))=rest.split_once(" certificate SHA-256 digest: "){
                let n:u32=num.parse().map_err(|_|"signer-number")?;
                if n==0 || n>64 || val.len()!=64 || !val.bytes().all(|c|c.is_ascii_hexdigit()) {return Err("digest");}
                if by_num.insert(n,val.to_ascii_lowercase()).is_some() {return Err("duplicate-signer");}
            }
        }
    }
    if by_num.is_empty() {return Err("no-signer-evidence");}
    if !by_num.keys().copied().eq(1..=(by_num.len() as u32)) {return Err("signer-gap");}
    let count=by_num.len();
    let set:Set=by_num.into_values().collect();
    if set.len()!=count {return Err("duplicate-digest");}
    Ok(set)
}
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State { Observed, Review, Block }
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Reason { SdkBelowMinimum, SdkEnough, SdkUnknown, AbiMatch, AbiReview, NoNativeDeclaration, AbiUnknown,
    SignatureVerified, SignatureUnknown, SplitReview, BadgingUnavailable, FeaturesUnknown, TargetSdkUnknown, PackageDifferent, PackageSame, PackageUnknown,
    VersionLower, VersionSame, VersionHigher, VersionUnknown, SignersMatch, SignersDiffer, SignersUnknown,
    NoProfile, RuntimeUnverified}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding { pub state:State, pub reason:Reason }
fn f(state:State,reason:Reason)->Finding {Finding{state,reason}}
pub fn check(a:&Apk,api:Option<u32>,abis:&Set)->Vec<Finding> {
    use Reason::*; use State::*;
    let mut out=vec![];
    if !a.badging_ok {out.push(f(Review,BadgingUnavailable));}
    out.push(if a.signers.is_some(){f(Observed,SignatureVerified)}else{f(Review,SignatureUnknown)});
    if a.split_unclear {out.push(f(Review,SplitReview));}
    if api.is_none() && abis.is_empty() {out.push(f(Review,NoProfile));}
    match (a.min_sdk,api){
        (Some(m),Some(v)) if v<m =>out.push(f(Block,SdkBelowMinimum)),
        (Some(_),Some(_))=>out.push(f(Observed,SdkEnough)),
        _=>out.push(f(Review,SdkUnknown))
    }
    if !a.badging_ok || abis.is_empty() {out.push(f(Review,AbiUnknown));}
    else if a.abis.is_empty() {out.push(f(Review,NoNativeDeclaration));}
    else if !a.abis.is_disjoint(abis){out.push(f(Observed,AbiMatch));}
    else {out.push(f(Review,AbiReview));}
    if a.target_sdk.is_none() {out.push(f(Review,TargetSdkUnknown));}
    if !a.features.is_empty(){out.push(f(Review,FeaturesUnknown));}
    out.push(f(Observed,RuntimeUnverified));
    out
}
pub fn compare(a:&Apk,b:&Apk)->Vec<Finding>{
    use Reason::*; use State::*;
    let mut v=vec![];
    v.push(match (&a.package,&b.package) {
        (Some(x),Some(y)) if x!=y =>f(Block,PackageDifferent),
        (Some(_),Some(_))=>f(Observed,PackageSame),
        _=>f(Review,PackageUnknown)});
    v.push(match (a.code,b.code) {
        (Some(x),Some(y)) if x>y=>f(Review,VersionLower),
        (Some(x),Some(y)) if x==y=>f(Review,VersionSame),
        (Some(_),Some(_))=>f(Observed,VersionHigher),
        _=>f(Review,VersionUnknown)});
    v.push(match (&a.signers,&b.signers){
        (Some(x),Some(y)) if x==y=>f(Observed,SignersMatch),
        (Some(_),Some(_))=>f(Review,SignersDiffer),
        _=>f(Review,SignersUnknown)});
    if a.split_unclear || b.split_unclear {v.push(f(Review,SplitReview));}
    v
}
pub fn strict_exit(f:&[Finding])->u8{
    if f.iter().any(|x|x.state==State::Block){3}
    else if f.iter().any(|x|x.state==State::Review){4}
    else {0}
}
pub fn parse_profile_abis(s:&str)->Option<Set>{
    let mut set=Set::new();
    for a in s.split(','){
        if !matches!(a,"arm64-v8a"|"armeabi-v7a"|"armeabi"|"x86"|"x86_64"|"riscv64"|"mips"|"mips64"){return None;}
        if !set.insert(a.to_owned()){return None;}
    }
    Some(set)
}
#[cfg(test)]
mod tests{
    use super::*;
    const SAMPLE:&str="package: name='com.example.test' versionCode='42' versionName='0.1' platformBuildVersionName='15' compileSdkVersion='35'\nsdkVersion:'23'\ntargetSdkVersion:'35'\nuses-permission: name='android.permission.INTERNET'\nnative-code: 'arm64-v8a' 'x86_64'\n";
    #[test] fn manifest(){let a=parse_badging(SAMPLE).unwrap();assert_eq!(a.code,Some(42));assert_eq!(a.min_sdk,Some(23));assert_eq!(a.target_sdk,Some(35));assert_eq!(a.abis.len(),2);assert_eq!(a.permissions.len(),1);}
    #[test] fn split(){assert!(parse_badging(&SAMPLE.replace("versionName='0.1'","split='config.arm64' versionName='0.1'")).unwrap().split_unclear);}
    #[test] fn api_preview(){assert_eq!(parse_badging(&SAMPLE.replace("sdkVersion:'23'","sdkVersion:'Baklava'")).unwrap().min_sdk,None);}
    #[test] fn missing_package(){assert!(parse_badging("").is_err());}
    #[test] fn duplicate_package(){assert!(parse_badging(&(SAMPLE.to_owned()+SAMPLE)).is_err());}
    #[test] fn invalid_perm(){assert!(parse_badging(&SAMPLE.replace("INTERNET","INTERNET|X")).is_err());}
    #[test] fn invalid_abi(){assert!(parse_badging(&SAMPLE.replace("arm64-v8a","arm64|x")).is_err());}
    #[test] fn duplicate_sdk(){assert!(parse_badging(&(SAMPLE.to_owned()+"sdkVersion:'23'\n")).is_err());}
    #[test] fn malformed_package(){assert!(parse_badging(&SAMPLE.replace("name='com.example.test'","name='bad")).is_err());}
    #[test] fn version_major(){assert_eq!(parse_badging(&SAMPLE.replace("versionCode='42'","versionCode='42' versionCodeMajor='1'")).unwrap().code,Some((1u64<<32)+42));}
    #[test] fn sdk_order(){assert!(parse_badging(&SAMPLE.replace("sdkVersion:'23'","sdkVersion:'99'")).is_err());}
    #[test] fn modern_min_sdk() {assert_eq!(parse_badging(&SAMPLE.replace("sdkVersion:", "minSdkVersion:")).unwrap().min_sdk,Some(23));}
    #[test] fn declared_features() {let a=parse_badging(&(SAMPLE.to_owned()+"feature-group: label=''\n  uses-feature: name='android.hardware.camera'\n")).unwrap();assert!(a.features.contains("android.hardware.camera"));assert!(check(&a,Some(35),&parse_profile_abis("arm64-v8a").unwrap()).contains(&f(State::Review,Reason::FeaturesUnknown)));}
    #[test] fn absent_native_review() {let a=parse_badging(&SAMPLE.replace("native-code: 'arm64-v8a' 'x86_64'\n","")).unwrap();assert!(check(&a,Some(35),&parse_profile_abis("arm64-v8a").unwrap()).contains(&f(State::Review,Reason::NoNativeDeclaration)));}
    #[test] fn signer_valid(){let s=parse_signers(&format!("Signer #1 certificate SHA-256 digest: {}\n", "A".repeat(64))).unwrap();assert!(s.contains(&"a".repeat(64)));}
    #[test] fn wrong_digest(){assert!(parse_signers("Signer #1 certificate SHA-256 digest: f").is_err());}
    #[test] fn signer_gap(){assert!(parse_signers(&format!("Signer #2 certificate SHA-256 digest: {}", "a".repeat(64))).is_err());}
    #[test] fn signer_duplicate(){let s=format!("Signer #1 certificate SHA-256 digest: {}\n","a".repeat(64));assert!(parse_signers(&(s.clone()+&s)).is_err());}
    #[test] fn signer_unknown(){assert!(parse_signers("Verified using v2 scheme: true").is_err());}
    #[test] fn min_block(){let a=parse_badging(SAMPLE).unwrap();assert_eq!(strict_exit(&check(&a,Some(22),&parse_profile_abis("arm64-v8a").unwrap())),3);}
    #[test] fn abi_mismatch_review(){let a=parse_badging(SAMPLE).unwrap();assert!(check(&a,Some(35),&parse_profile_abis("armeabi-v7a").unwrap()).contains(&f(State::Review,Reason::AbiReview)));}
    #[test] fn signer_mismatch_review(){let mut a=parse_badging(SAMPLE).unwrap();let mut b=a.clone();a.signers=Some(Set::from(["a".repeat(64)]));b.signers=Some(Set::from(["b".repeat(64)]));assert_eq!(strict_exit(&compare(&a,&b)),4);}
    #[test] fn package_mismatch_block(){let a=parse_badging(SAMPLE).unwrap();let b=parse_badging(&SAMPLE.replace("com.example.test","org.example.other")).unwrap();assert_eq!(strict_exit(&compare(&a,&b)),3);}
}
