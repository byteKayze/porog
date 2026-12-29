mod model;
mod process;
use model::*;
use std::collections::BTreeMap;
use std::env;
use std::ffi::{OsStr, OsString};
use std::fs::{File, OpenOptions};
use std::io::{self,Read,Write};
use sha2::{Digest,Sha256};
use std::path::{Path,PathBuf};
use std::process::ExitCode;
use std::time::Duration;

#[derive(Clone, Copy)] struct Lang(bool);
impl Lang {fn t(self,ru:&'static str,en:&'static str)->&'static str{if self.0{ru}else{en}}}
fn fixed_error(l:Lang,e:&str)->String {format!("POROG: {} ({e})\n",l.t("не удалось выполнить операцию","operation rejected"))}
fn validate_file(p:&Path,apk:bool)->Result<PathBuf,&'static str>{
    let m=std::fs::symlink_metadata(p).map_err(|_|"file-missing")?;
    if !m.is_file() || m.file_type().is_symlink(){return Err("nonregular-or-symlink");}
    if apk && (m.len()==0 || m.len()>4*1024*1024*1024){return Err("apk-size");}
    std::fs::canonicalize(p).map_err(|_|"file-path")
}
fn tool_path(p:&Path)->Result<PathBuf,&'static str>{
    // Installed tool binaries may be symlinks. Resolve and verify the target,
    // invoking only that canonical path; trust SDK tools supplied by operator.
    let p=std::fs::canonicalize(p).map_err(|_|"tool-path")?;
    if !std::fs::metadata(&p).map_err(|_|"tool-metadata")?.is_file(){return Err("tool-not-file");}
    if cfg!(windows) && !p.extension().and_then(OsStr::to_str).is_some_and(|s|s.eq_ignore_ascii_case("exe")){return Err("windows-tool-requires-exe");}
    Ok(p)
}
// Windows Java launcher/JAR handling rejects verbatim disk paths. Keep the
// original canonical APK and native tool paths; adapt only Java and its JAR.
#[cfg(windows)]
fn ordinary_java_disk_path(p:&Path)->Result<PathBuf,&'static str>{
    use std::os::windows::ffi::OsStrExt;
    use std::path::{Component,Prefix};
    let mut parts=p.components();
    let disk=match parts.next(){
        Some(Component::Prefix(x))=>match x.kind(){
            Prefix::VerbatimDisk(d)=>d,
            _=>return Err("java-path-unsupported"),
        },
        _=>return Err("java-path-unsupported"),
    };
    if !matches!(parts.next(),Some(Component::RootDir)) {return Err("java-path-unsupported");}
    let mut ordinary=PathBuf::from(format!("{}:\\",char::from(disk)));
    for component in parts{
        let Component::Normal(name)=component else{return Err("java-path-ambiguous");};
        let s=name.to_str().ok_or("java-path-unsupported")?;
        // Ordinary Win32 path parsing can reinterpret trailing dots/spaces,
        // device names and special characters even after canonicalization.
        if s.is_empty() || s.ends_with(['.',' ']) || s.chars().any(|c|c.is_control() || "<>:\"/\\|?*".contains(c)){
            return Err("java-path-ambiguous");
        }
        let stem=s.split('.').next().unwrap_or("").trim_end_matches(' ').to_ascii_uppercase();
        if matches!(stem.as_str(),"CON"|"PRN"|"AUX"|"NUL"|"CONIN$"|"CONOUT$"|"CLOCK$") ||
            stem.strip_prefix("COM").or_else(||stem.strip_prefix("LPT")).is_some_and(|n|
                matches!(n,"0"|"1"|"2"|"3"|"4"|"5"|"6"|"7"|"8"|"9"|"¹"|"²"|"³")){
            return Err("java-path-ambiguous");
        }
        ordinary.push(name);
    }
    // Do not assume Java accepts ordinary paths above the Win32 MAX_PATH limit.
    if ordinary.as_os_str().encode_wide().count()>=260{return Err("java-path-too-long");}
    Ok(ordinary)
}
#[cfg(windows)]
fn java_compatible_path(p:PathBuf)->Result<PathBuf,&'static str>{
    let ordinary=ordinary_java_disk_path(&p)?;
    // Re-resolve the ordinary spelling; never pass a different file to Java.
    if std::fs::canonicalize(&ordinary).map_err(|_|"java-path-identity")?!=p{
        return Err("java-path-identity");
    }
    Ok(ordinary)
}
#[cfg(not(windows))]
fn java_compatible_path(p:PathBuf)->Result<PathBuf,&'static str>{Ok(p)}
fn metadata_stamp(p:&Path)->Result<(u64,Option<std::time::SystemTime>),&'static str>{
    let m=std::fs::metadata(p).map_err(|_|"apk-metadata")?;
    if !m.is_file(){return Err("apk-not-file");}
    Ok((m.len(),m.modified().ok()))
}
fn hash_file(p:&Path)->Result<String,&'static str>{
    let mut file=File::open(p).map_err(|_|"apk-open")?;
    let mut hash=Sha256::new();
    let mut buf=vec![0u8;128*1024];
    let mut size=0u64;
    loop{
        let n=file.read(&mut buf).map_err(|_|"apk-read")?;
        if n==0{break;}
        size+=n as u64;
        if size>4*1024*1024*1024{return Err("apk-size");}
        hash.update(&buf[..n]);
    }
    if size==0{return Err("apk-size");}
    Ok(format!("{:x}",hash.finalize()))
}
struct Tools {aapt:PathBuf, signer:PathBuf, jar:Option<PathBuf>, timeout:Duration}
fn tools(opts:&BTreeMap<String,OsString>)->Result<Tools,&'static str>{
    let aapt=tool_path(Path::new(opts.get("--aapt2").ok_or("missing-aapt2")?))?;
    let jar=opts.get("--apksigner-jar");
    let direct=opts.get("--apksigner");
    let (signer,jar)=match (direct,jar,opts.get("--java")){
        (Some(p),None,None)=>(tool_path(Path::new(p))?,None),
        (None,Some(j),Some(java))=>{
            let exe=tool_path(Path::new(java))?;
            let jar=validate_file(Path::new(j),false)?;
            (java_compatible_path(exe)?,Some(java_compatible_path(jar)?))
        },
        _=>return Err("choose-apksigner-or-jar-java")
    };
    let ms=opts.get("--timeout-ms").map(|v|v.to_str().and_then(|s|s.parse::<u64>().ok()).ok_or("timeout-value")).transpose()?.unwrap_or(15_000);
    if !(100..=120_000).contains(&ms){return Err("timeout-range");}
    Ok(Tools{aapt,signer,jar,timeout:Duration::from_millis(ms)})
}
fn inspect(p:&Path,t:&Tools)->Result<(Apk,Option<&'static str>),&'static str>{
    let p=validate_file(p,true)?;
    let before=metadata_stamp(&p)?;
    let input_hash=hash_file(&p)?;
    let badging=process::run(&t.aapt,&[OsStr::new("dump"),OsStr::new("badging"),p.as_os_str()],t.timeout).and_then(|x|parse_badging(&x));
    let (mut a,err)=match badging {Ok(a)=>(a,None),Err(e)=>(Apk::default(),Some(e))};
    let mut args=vec![];
    if let Some(j)=&t.jar{args.extend([OsStr::new("-jar"),j.as_os_str()]);}
    args.extend([OsStr::new("verify"),OsStr::new("--print-certs"),p.as_os_str()]);
    match process::run(&t.signer,&args,t.timeout).and_then(|x|parse_signers(&x)){
        Ok(s)=>a.signers=Some(s),Err(e)=>a.signature_error=Some(e)
    }
    if before!=metadata_stamp(&p)? || input_hash!=hash_file(&p)?{return Err("apk-changed");}
    a.sha256=Some(input_hash);
    Ok((a,err))
}
fn reason(l:Lang,r:Reason)->&'static str{
    use Reason::*;
    match r{
      SdkBelowMinimum=>l.t("API устройства ниже minSdk APK.","Device API is below APK minSdk."),
      SdkEnough=>l.t("API устройства не ниже заявленного minSdk.","Device API meets declared minSdk."),
      SdkUnknown=>l.t("minSdk или API устройства неизвестен.","minSdk or target device API unknown."),
      AbiMatch=>l.t("Есть пересечение объявленных ABI с профилем.","Declared native ABIs overlap the profile."),
      AbiReview=>l.t("Нет пересечения ABI; проверьте полный список ABI, трансляцию и split.","No ABI overlap; check full device ABI list, translation and splits."),
      NoNativeDeclaration=>l.t("AAPT2 не объявил native-code; универсальность не доказана.","AAPT2 did not declare native-code; universal support is not proven."),
      AbiUnknown=>l.t("ABI профиля/данные APK отсутствуют.","ABI profile or APK metadata missing."),
      SignatureVerified=>l.t("apksigner завершился успешно; SHA-256 подписантов получены.","apksigner succeeded; signer SHA-256 digests obtained."),
      SignatureUnknown=>l.t("Проверка подписи не подтверждена; это не заключение о вредоносности.","Signature verification unconfirmed; not a malware verdict."),
      SplitReview=>l.t("Обнаружен split-признак; набор split APK не проверяется.","Split evidence present; full split APK set is unverified."),
      BadgingUnavailable=>l.t("Не получены достоверные данные AAPT2.","AAPT2 metadata unavailable."),
      FeaturesUnknown=>l.t("Заявленные/выведенные AAPT2 features не сверены с устройством.","AAPT2 declared/implied features have not been matched to the device."),
      TargetSdkUnknown=>l.t("targetSdk неизвестен: не проверены правила OS.","targetSdk is unavailable: OS policies unassessed."),
      PackageDifferent=>l.t("ID пакета отличается: не обновление того же приложения.","Different package ID: not an update to the same application."),
      PackageSame=>l.t("ID пакета совпадает.","Package IDs match."),
      PackageUnknown=>l.t("Не удалось сравнить ID пакета.","Cannot compare package IDs."),
      VersionLower=>l.t("versionCode ниже: возможен downgrade, проверьте правила Android.","Lower versionCode: possible downgrade; check Android rules."),
      VersionSame=>l.t("versionCode равен: это не повышение версии.","Same versionCode: not a version increase."),
      VersionHigher=>l.t("versionCode выше.","versionCode increased."),
      VersionUnknown=>l.t("Не удалось сравнить versionCode.","Cannot compare versionCode."),
      SignersMatch=>l.t("Наборы SHA-256 подтверждённых подписантов совпадают.","Verified signer SHA-256 sets match."),
      SignersDiffer=>l.t("Подписанты различаются: проверьте signing lineage/ротацию; не удаляйте старый APK вслепую.","Signer sets differ: investigate signing lineage/rotation; do not blindly uninstall."),
      SignersUnknown=>l.t("Недостаточно данных для сравнения подписи.","Insufficient verified signature evidence."),
      NoProfile=>l.t("Профиль устройства не указан.","No target device profile supplied."),
      RuntimeUnverified=>l.t("Установка, required features, правила магазина/OS и работа приложения не тестировались.","Install, required features, store/OS policies, and runtime are untested."),
    }
}
fn state_label(l:Lang,s:State)->&'static str{
    match s{State::Observed=>l.t("ФАКТ","FACT"),State::Review=>l.t("ПРОВЕРИТЬ","REVIEW"),State::Block=>l.t("БЛОК","BLOCK")}
}
fn table(l:Lang,title:&str,a:&Apk,err:Option<&str>,md:bool)->String{
    let mut s=format!("\n{} {}\n",if md{"##"}else{"──"},title);
    let unknown=l.t("неизвестно","unknown");
    let value=|v:Option<u32>|v.map(|n|n.to_string()).unwrap_or_else(||unknown.into());
    for (name,val) in [
      (l.t("Пакет","Package"),a.package.as_deref().unwrap_or(unknown).to_owned()),
      ("APK SHA-256",a.sha256.as_deref().unwrap_or(unknown).to_owned()),
      ("versionCode",a.code.map(|x|x.to_string()).unwrap_or_else(||unknown.into())),
      ("minSdk",value(a.min_sdk)),("targetSdk",value(a.target_sdk)),
      ("ABI",if a.abis.is_empty(){l.t("не заявлены / неизвестно","not declared / unknown").into()}else{a.abis.iter().cloned().collect::<Vec<_>>().join(", ")}),
      (l.t("Features (объявлены/выведены)","Features (declared/implied)"),if a.badging_ok{a.features.len().to_string()}else{unknown.into()}),
      (l.t("Разрешения (объявления)","Permissions (declarations)"),if a.badging_ok{a.permissions.len().to_string()}else{unknown.into()}),
      (l.t("Подпись","Signature"),if a.signers.is_some(){l.t("подтверждена apksigner","verified by apksigner").into()}else{format!("{} ({})",unknown,a.signature_error.unwrap_or("none"))}),
    ]{
        s.push_str(&format!("  {name}: {val}\n"));
    }
    if let Some(err)=err{s.push_str(&format!("  AAPT2: {unknown} ({err})\n"));}
    if a.target_sdk.is_none() || a.min_sdk.is_none(){s.push_str(&format!("  {}\n",l.t("Некоторые SDK-данные отсутствуют/preview.","Some SDK fields are unavailable/preview.")));}
    if let Some(signers)=&a.signers {
        for h in signers {s.push_str(&format!("  SHA-256: {h}\n"));}
    }
    for feature in &a.features{s.push_str(&format!("  feature: {feature}\n"));}
    if !a.permissions.is_empty() {
        for p in &a.permissions{s.push_str(&format!("  • {p}\n"));}
    }
    s
}
fn report(l:Lang,items:&[(Apk,Option<&'static str>)],api:Option<u32>,abis:&Set,md:bool)->(String,u8){
    let h=if md{"# POROG · 0.1.0"}else{"╭─ ПОРОГ / POROG · 0.1.0\n╰─ Android preflight / read-only"};
    let mut s=format!("{h}\n{}\n",l.t("Локальная проверка APK. Не установщик и не антивирус.","Local APK evidence. Not an installer or antivirus."));
    if let Some(n)=api{s.push_str(&format!("  API: {n}\n"));}
    if !abis.is_empty(){s.push_str(&format!("  ABI: {}\n",abis.iter().cloned().collect::<Vec<_>>().join(", ")));}
    for (i,(a,e)) in items.iter().enumerate(){s.push_str(&table(l,if items.len()==1{l.t("APK","APK")}else if i==0{l.t("Старый APK","Old APK")}else{l.t("Новый APK","New APK")},a,*e,md));}
    let mut findings=check(&items.last().unwrap().0,api,abis);
    if items.len()==2{
        let (a,b)=(&items[0].0,&items[1].0);
        findings.extend(compare(a,b));
        if a.badging_ok && b.badging_ok {
            s.push_str(&format!("\n{} {}\n",if md{"##"}else{"──"},l.t("Изменения разрешений","Permission changes")));
            let (add,remove)=(b.permissions.difference(&a.permissions).collect::<Vec<_>>(),a.permissions.difference(&b.permissions).collect::<Vec<_>>());
            if add.is_empty() && remove.is_empty(){s.push_str(&format!("  {}\n",l.t("Нет изменений в именах объявленных разрешений.","No changes in declared permission names.")));}
            for p in add{s.push_str(&format!("  + {p}\n"));}
            for p in remove{s.push_str(&format!("  - {p}\n"));}
            s.push_str(&format!("  {}\n",l.t("Учитываются имена, не maxSdk/flags/эффективные grants.","Names only, not maxSdk/flags/effective grants.")));
        }
    }
    let code=strict_exit(&findings);
    s.push_str(&format!("\n{} {}\n",if md{"##"}else{"──"},l.t("Проверки / доказательства","Checks / evidence")));
    for x in findings{s.push_str(&format!("  [{}] {}\n",state_label(l,x.state),reason(l,x.reason)));}
    let verdict=match code{
      3=>l.t("БЛОК: есть конкретное несоответствие.","BLOCK: specific incompatibility observed."),
      4=>l.t("ПРОВЕРИТЬ: есть неустановленные факты или предупреждения.","REVIEW: unknown evidence or warnings."),
      _=>l.t("НЕТ ИЗВЕСТНЫХ БЛОКОВ в рамках проверок; установка не гарантирована.","NO KNOWN BLOCKS within this scope; installation not guaranteed.")
    };
    s.push_str(&format!("\n{verdict}\n"));
    (s,code)
}
fn help(l:Lang)->String{
    format!("POROG / apkfit 0.1.0\n{}\n\n  apkfit inspect APK --aapt2 PATH --apksigner PATH [--api N --abi LIST]\n  apkfit compare OLD NEW --aapt2 PATH --apksigner PATH [--api N --abi LIST]\n  apkfit demo [--lang ru|en] [--out NEW.md]\n  apkfit --help [--lang ru|en]\n\n{}\n  --apksigner-jar FILE --java PATH  {}\n  --lang ru|en  --timeout-ms 100..120000  --out NEW.md  --strict\n\n{}\n",
    l.t("Проверка совместимости и подписи локальных APK, только чтение.","Read-only offline APK compatibility and signer evidence."),
    l.t("ABI: через запятую, например arm64-v8a,armeabi-v7a. Укажите полный список устройства.","ABI comma-separated, e.g. arm64-v8a,armeabi-v7a. Supply the complete device ABI list."),
    l.t("для Windows: путь к apksigner.jar и java.exe","on Windows: apksigner.jar and java.exe paths"),
    l.t("--strict: блок 3, проверить 4, нет известных блоков 0; ошибка ввода/IO 2. Без --strict отчёт 0. Новые файлы, без перезаписи; никаких установок.","--strict: block 3, review 4, no known blocks 0; input/I/O 2. Report without strict is 0. New files only, no overwrite or installation."))
}
fn write_out(p:&Path,s:&str)->Result<(),&'static str>{
    if p.extension().and_then(OsStr::to_str)!=Some("md"){return Err("output-needs-md");}
    let mut f:File=OpenOptions::new().write(true).create_new(true).open(p).map_err(|_|"output-new-file")?;
    f.write_all(s.as_bytes()).map_err(|_|"output-write")?;
    f.sync_all().map_err(|_|"output-sync")
}
fn opts(args:&[OsString])->Result<BTreeMap<String,OsString>,&'static str>{
    let mut opts=BTreeMap::new();let mut i=0;
    while i<args.len(){
      let k=args[i].to_str().ok_or("option-utf8")?;
      if k=="--strict" {
        if opts.insert(k.to_owned(),OsString::new()).is_some(){return Err("duplicate-option");}i+=1;continue;
      }
      if !matches!(k,"--aapt2"|"--apksigner"|"--apksigner-jar"|"--java"|"--api"|"--abi"|"--lang"|"--timeout-ms"|"--out"){return Err("unknown-option");}
      let v=args.get(i+1).ok_or("missing-value")?;
      if v.is_empty() || v.to_str().is_some_and(|x|x.starts_with("--")){return Err("missing-value");}
      if opts.insert(k.to_owned(),v.clone()).is_some(){return Err("duplicate-option");}i+=2;
    }
    Ok(opts)
}
fn read_lang(o:&BTreeMap<String,OsString>)->Result<Lang,&'static str>{
    match o.get("--lang").and_then(|x|x.to_str()){None|Some("ru")=>Ok(Lang(true)),Some("en")=>Ok(Lang(false)),_=>Err("lang")}
}
fn run(a:Vec<OsString>)->Result<u8,&'static str>{
    let cmd=a.first().and_then(|x|x.to_str()).unwrap_or("--help");
    let count=match cmd{"inspect"=>1,"compare"=>2,"demo"|"--help"|"help"|"--version"=>0,_=>return Err("command")};
    if a.len()<1+count && count>0{return Err("missing-apk");}
    let opts=opts(a.get(1+count..).unwrap_or(&[]))?;
    let l=read_lang(&opts)?;
    if matches!(cmd,"--help"|"help"|"--version"){
        if opts.keys().any(|k|k!="--lang"){return Err("help-options");}
        print!("{}",if cmd=="--version"{"POROG / apkfit 0.1.0\n".into()}else{help(l)});return Ok(0);
    }
    let (items,api,abis)=if cmd=="demo"{
        if opts.keys().any(|k|!matches!(k.as_str(),"--lang"|"--out"|"--strict")){return Err("demo-options");}
        let mut a=parse_badging("package: name='example.demo' versionCode='1'\nminSdkVersion:'23'\ntargetSdkVersion:'36'\nuses-permission: name='android.permission.INTERNET'\nnative-code: 'arm64-v8a'\n").unwrap();
        let mut b=a.clone();b.code=Some(2);b.min_sdk=Some(35);b.permissions.insert("android.permission.CAMERA".into());
        a.signers=Some(Set::from(["a".repeat(64)]));b.signers=a.signers.clone();
        (vec![(a,None),(b,None)],Some(33),parse_profile_abis("arm64-v8a").unwrap())
    }else{
        let api=opts.get("--api").map(|v|v.to_str().and_then(|s|s.parse::<u32>().ok()).filter(|n|(1..=10_000).contains(n)).ok_or("api-value")).transpose()?;
        let abis=opts.get("--abi").map(|v|v.to_str().and_then(parse_profile_abis).ok_or("abi-profile")).transpose()?.unwrap_or_default();
        let t=tools(&opts)?;
        let mut result=vec![];
        for p in &a[1..=count]{result.push(inspect(Path::new(p),&t)?);}
        (result,api,abis)
    };
    let (mut out,code)=report(l,&items,api,&abis,false);
    if cmd=="demo"{out=format!("{}\n{out}",l.t("СИНТЕТИЧЕСКОЕ ДЕМО · не реальные APK","SYNTHETIC DEMO · not real APKs"));}
    if let Some(p)=opts.get("--out"){
        let (mut md,_)=report(l,&items,api,&abis,true);
        if cmd=="demo"{md=format!("**{}**\n\n{md}",l.t("СИНТЕТИЧЕСКОЕ ДЕМО","SYNTHETIC DEMO"));}
        write_out(Path::new(p),&md)?;
    }
    io::stdout().write_all(out.as_bytes()).map_err(|_|"stdout")?;
    Ok(if opts.contains_key("--strict"){code}else{0})
}
fn main()->ExitCode{
    let args:Vec<_>=env::args_os().skip(1).collect();
    let lang=Lang(!args.windows(2).any(|p|p[0]=="--lang" && p[1]=="en"));
    match run(args){
      Ok(c)=>ExitCode::from(c),Err(e)=>{eprint!("{}",fixed_error(lang,e));ExitCode::from(2)}
    }
}

#[cfg(all(test,windows))]
mod java_path_tests{
    use super::*;
    #[test]
    fn java_disk_conversion_keeps_names(){
        let input=Path::new(r"\\?\C:\Program Files\SDK пример\lib\apksigner.jar");
        assert_eq!(ordinary_java_disk_path(input).unwrap(),PathBuf::from(r"C:\Program Files\SDK пример\lib\apksigner.jar"));
    }
    #[test]
    fn java_path_rejects_non_disk_and_ambiguous_names(){
        for p in [r"\\?\UNC\server\share\app.jar",r"\\.\C:\app.jar",r"C:\app.jar",r"app.jar"]{
            assert_eq!(ordinary_java_disk_path(Path::new(p)),Err("java-path-unsupported"),"{p}");
        }
        for p in [r"\\?\C:\folder.\app.jar",r"\\?\C:\folder \app.jar",r"\\?\C:\CON.txt\app.jar",r"\\?\C:\LPT¹.jar",r"\\?\C:\app.jar:stream"]{
            assert_eq!(ordinary_java_disk_path(Path::new(p)),Err("java-path-ambiguous"),"{p}");
        }
        let long=format!(r"\\?\C:\{}\app.jar","x".repeat(250));
        assert_eq!(ordinary_java_disk_path(Path::new(&long)),Err("java-path-too-long"));
    }
    #[test]
    fn java_path_resolves_same_actual_files(){
        let exe=std::env::current_exe().unwrap();
        let canonical_exe=tool_path(&exe).unwrap();
        let ordinary_exe=java_compatible_path(canonical_exe.clone()).unwrap();
        assert_eq!(std::fs::canonicalize(&ordinary_exe).unwrap(),canonical_exe);
        let unique=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
        let dir=std::env::temp_dir().join(format!("porog java path test {} {unique}",std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let jar=dir.join("synthetic signer.jar");
        std::fs::write(&jar,b"synthetic path test").unwrap();
        let canonical_jar=validate_file(&jar,false).unwrap();
        let ordinary_jar=java_compatible_path(canonical_jar.clone()).unwrap();
        assert_eq!(std::fs::canonicalize(&ordinary_jar).unwrap(),canonical_jar);
        assert_eq!(std::fs::read(&ordinary_jar).unwrap(),b"synthetic path test");
        std::fs::remove_file(jar).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
}
