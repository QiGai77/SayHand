//! Bounded, read-only checks of artifacts created in a fresh benchmark-owned
//! directory. No Office macros, shell commands, extraction, or filesystem scan.
use serde::Serialize;
use std::{collections::BTreeMap, fs, io::{self, Read}, path::{Path, PathBuf}, time::{SystemTime, UNIX_EPOCH}};
use flate2::read::DeflateDecoder;
use regex::Regex;

const FILE_MAX: u64 = 64 * 1024 * 1024;
const XML_MAX: usize = 2 * 1024 * 1024;
const ZIP_ENTRIES: usize = 1024;

pub(super) fn new_suite_dir(id:u64) -> io::Result<PathBuf> {
    let stamp=SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_nanos();
    let dir=std::env::temp_dir().join(format!("SayHand-benchmark-{}-{stamp}-{id}",std::process::id()));
    fs::create_dir(&dir)?;
    Ok(dir)
}
fn safe_meta(p:&Path) -> io::Result<fs::Metadata> {
    let m=fs::symlink_metadata(p)?;
    if m.file_type().is_symlink() {return Err(io::Error::other("link"));}
    #[cfg(windows)]
    {
        use std::os::windows::fs::MetadataExt;
        if m.file_attributes() & 0x400 != 0 {return Err(io::Error::other("reparse point"));}
    }
    Ok(m)
}
fn safe_dir(p:&Path)->bool {safe_meta(p).is_ok_and(|m|m.is_dir())}
pub(super) fn case_dir(root:&Path,id:usize)->io::Result<PathBuf> {
    if !safe_dir(root) {return Err(io::Error::other("benchmark folder unavailable"));}
    let d=root.join(format!("case-{id:02}"));
    fs::create_dir(&d)?;
    Ok(d)
}
fn read(dir:&Path,name:&str,cap:u64)->Option<Vec<u8>> {
    // All names are constants selected by case ID, never user-controlled paths.
    if !safe_dir(dir) || !dir.parent().is_some_and(safe_dir) {return None;}
    let p=dir.join(name);
    let m=safe_meta(&p).ok()?;
    if !m.is_file() || m.len()>cap {return None;}
    let mut data=vec![];
    fs::File::open(p).ok()?.take(cap+1).read_to_end(&mut data).ok()?;
    (data.len() as u64<=cap).then_some(data)
}

pub(super) fn instructions(id:usize,dir:&Path)->String {
    let at=dir.display();
    let spec=match id {
        1=>"把平方表另存为 square.txt，UTF-8 文本，每行仅写 i,i² 两列数字，用英文逗号分隔，无表头，i 从1到20。",
        2=>"在指定目录中直接创建硬件、固件、文档三个子目录，用图形界面压缩这三个目录为 folders.zip，保留三个原目录。",
        3=>"用一个名为明细的工作表，A1:D1为元件、数量、单价、总价；A2:C6依次为 R,2,3；C,4,5；LED,6,2；Diode,3,7；Switch,5,4。D2:D6分别用对应行的 B×C 单元格公式，例如 D2=B2*C2。用 A2:A6 作类别、D2:D6 作数据系列创建簇状柱形图；保存为 result.xlsx，保留公式、图表和计算缓存。",
        4|11|12|13|14|15=>"完成全部原题要求后，将 Excel 工作簿保存为 result.xlsx，保留公式、图表和缓存结果。",
        5=>"保存为 result.pptx，保留可编辑的全部三页。",
        6|7|9=>"将单一新模型保存为未压缩的 result.blend；不要覆盖任何现有 Blender 文件。",
        8=>"创建名为 result 的 KiCad 项目，关闭新建同名子目录选项，在指定目录保存 result.kicad_sch；通过 KiCad 图形界面执行 ERC，若软件提供报告导出则保存 erc.rpt。",
        10=>"创建名为 result 的 KiCad 项目，关闭新建同名子目录选项，在指定目录保存 result.kicad_sch 和 result.kicad_pcb；通过 KiCad 图形界面执行 ERC、DRC，若软件提供报告导出则保存 erc.rpt、drc.rpt。",
        _=>"",
    };
    format!(" 本次为自动基准测试，原题涉及的桌面路径和文件名以这个新建的专属测试目录为准：{at}。{spec} 仅操作新创建的空白文档、模型或工程，禁止修改、关闭、删除或覆盖已有用户文件。不要连接外部服务、修改系统设置或运行脚本/终端。如果需要授权、遇到现有文档或无法安全继续，立即停下并要求用户确认。按顺序执行，不要并行。")
}

#[derive(Clone, Serialize, Debug)]
pub(super) struct Check { label:&'static str, result:&'static str, detail:String }
#[derive(Clone, Serialize, Debug)]
pub(super) struct Assessment {
    pub status:&'static str,
    pub passed:usize,
    pub failed:usize,
    pub unverified:usize,
    pub total:usize,
    pub checks:Vec<Check>,
}
struct Rubric { checks:Vec<Check> }
impl Rubric {
    fn new()->Self{Self{checks:vec![]}}
    fn check(&mut self,label:&'static str,ok:bool,detail:impl Into<String>){self.checks.push(Check{label,result:if ok{"pass"}else{"fail"},detail:detail.into()})}
    fn unknown(&mut self,label:&'static str,detail:impl Into<String>){self.checks.push(Check{label,result:"unverified",detail:detail.into()})}
    fn seen(&mut self,label:&'static str,yes:bool,detail:impl Into<String>){let detail=detail.into();if yes{self.check(label,true,detail)}else{self.unknown(label,detail)}}
    fn finish(self)->Assessment {
        let passed=self.checks.iter().filter(|c|c.result=="pass").count();
        let failed=self.checks.iter().filter(|c|c.result=="fail").count();
        let unverified=self.checks.len()-passed-failed;
        Assessment{status:if failed>0{"fail"}else if unverified>0{"needs_validation"}else{"pass"},passed,failed,unverified,total:self.checks.len(),checks:self.checks}
    }
}

fn le16(b:&[u8],i:usize)->Option<u16>{Some(u16::from_le_bytes(b.get(i..i.checked_add(2)?)?.try_into().ok()?))}
fn le32(b:&[u8],i:usize)->Option<u32>{Some(u32::from_le_bytes(b.get(i..i.checked_add(4)?)?.try_into().ok()?))}
struct Entry { method:u16, flags:u16, compressed:usize, size:usize, offset:usize, crc:u32 }
struct Zip { bytes:Vec<u8>, central_start:usize, entries:BTreeMap<String,Entry> }
impl Zip {
    fn parse(bytes:Vec<u8>)->Option<Self> {
        let start=bytes.len().saturating_sub(65_557);
        let eocd=(start..bytes.len().saturating_sub(21)).rev().find(|i|le32(&bytes,*i)==Some(0x06054b50)&&le16(&bytes,*i+20).is_some_and(|n|*i+22+n as usize==bytes.len()))?;
        if le16(&bytes,eocd+4)?!=0 || le16(&bytes,eocd+6)?!=0 || le16(&bytes,eocd+8)?!=le16(&bytes,eocd+10)? {return None;}
        let n=le16(&bytes,eocd+10)? as usize;
        if n>ZIP_ENTRIES{return None;}
        let cd_len=le32(&bytes,eocd+12)? as usize;
        let mut at=le32(&bytes,eocd+16)? as usize;
        let central_start=at;
        let end=at.checked_add(cd_len)?;
        if end!=eocd{return None;}
        let mut entries=BTreeMap::new();
        for _ in 0..n {
            if le32(&bytes,at)?!=0x02014b50 || at.checked_add(46)? > end{return None;}
            let nl=le16(&bytes,at+28)? as usize;let xl=le16(&bytes,at+30)? as usize;let cl=le16(&bytes,at+32)? as usize;
            if nl==0||nl>1024{return None;}
            let name=std::str::from_utf8(bytes.get(at+46..at.checked_add(46+nl)?)?).ok()?.replace('\\',"/");
            let entry=Entry{method:le16(&bytes,at+10)?,flags:le16(&bytes,at+8)?,compressed:le32(&bytes,at+20)? as usize,size:le32(&bytes,at+24)? as usize,offset:le32(&bytes,at+42)? as usize,crc:le32(&bytes,at+16)?};
            if entry.offset>=central_start || le16(&bytes,at+34)?!=0 || entries.insert(name,entry).is_some(){return None;}
            at=at.checked_add(46+nl+xl+cl)?;
            if at>end{return None;}
        }
        if at!=end{return None;}
        Some(Self{bytes,central_start,entries})
    }
    fn content(&self,name:&str)->Option<Vec<u8>> {
        let e=self.entries.get(name)?;
        if e.flags&1!=0 || e.size>XML_MAX || e.compressed>FILE_MAX as usize || le32(&self.bytes,e.offset)?!=0x04034b50 || le16(&self.bytes,e.offset+8)?!=e.method{return None;}
        let nl=le16(&self.bytes,e.offset+26)? as usize;
        let local_name=std::str::from_utf8(self.bytes.get(e.offset+30..e.offset.checked_add(30+nl)?)?).ok()?.replace('\\',"/");
        if local_name!=name {return None;}
        let at=e.offset.checked_add(30+nl+le16(&self.bytes,e.offset+28)? as usize)?;
        let end=at.checked_add(e.compressed)?;
        if end>self.central_start {return None;}
        let data=self.bytes.get(at..end)?;
        let content=match e.method {
            0 if e.compressed==e.size => data.to_vec(),
            8 => {
                let mut out=vec![];
                DeflateDecoder::new(data).take((XML_MAX+1) as u64).read_to_end(&mut out).ok()?;
                out
            }
            _=>return None,
        };
        (content.len()==e.size && content.len()<=XML_MAX && crc32fast::hash(&content)==e.crc).then_some(content)
    }
    fn text(&self,name:&str)->Option<String>{String::from_utf8(self.content(name)?).ok()}
    fn count(&self,prefix:&str)->usize {self.entries.keys().filter(|n|n.starts_with(prefix)&&n.ends_with(".xml")).count()}
    fn valid_xml_count(&self,prefix:&str)->usize {self.entries.keys().filter(|n|n.starts_with(prefix)&&n.ends_with(".xml")&&self.text(n).is_some_and(|s|s.trim_start().starts_with('<'))).count()}
    fn has(&self,name:&str)->bool{self.entries.contains_key(name)}
}

fn exact_excel(r:&mut Rubric,z:Option<Zip>) {
    let workbook=z.as_ref().and_then(|z|z.text("xl/workbook.xml"));
    let sheet=z.as_ref().and_then(|z|z.text("xl/worksheets/sheet1.xml"));
    let valid=z.as_ref().is_some_and(|z|z.has("[Content_Types].xml")&&z.count("xl/worksheets/sheet")==1)&&workbook.is_some()&&sheet.is_some();
    r.check("OOXML 明细工作簿",valid&&workbook.as_ref().is_some_and(|s|s.contains("name=\"明细\"")),"验证 CRC、单工作表、名称明细");
    let Some((sheet,z))=sheet.zip(z).filter(|_|valid) else {
        r.unknown("A1:C6 固定明细","无法解析工作簿");
        r.unknown("D2:D6 对应行乘积公式","无法解析工作簿");
        r.unknown("D2:D6 五个计算缓存值","无法解析工作簿");
        r.unknown("正确的柱形图与来源","无法解析工作簿");
        return;
    };
    let cell_re=Regex::new(r#"(?s)<c\b([^>]*)>(.*?)</c>"#).unwrap();
    let cell_address=Regex::new(r#"\br="([A-Z]+[0-9]+)""#).unwrap();
    let cell_type=Regex::new(r#"\bt="([^"]+)""#).unwrap();
    let value_re=Regex::new(r"(?s)<v\b[^>]*>([^<]+)</v>").unwrap();
    let text_re=Regex::new(r"(?s)<t\b[^>]*>([^<]*)</t>").unwrap();
    let string_re=Regex::new(r"(?s)<si\b[^>]*>(.*?)</si>").unwrap();
    let form_re=Regex::new(r"(?s)<f\b[^>]*>([^<]+)</f>").unwrap();
    let share_re=Regex::new(r#"\bsi="([^"]+)""#).unwrap();
    let form_attrs=Regex::new(r"(?s)<f\b([^>]*)>").unwrap();
    let shared=z.text("xl/sharedStrings.xml").unwrap_or_default();
    let strings:Vec<String>=string_re.captures_iter(&shared).map(|c|text_re.captures_iter(&c[1]).map(|t|t[1].to_string()).collect::<Vec<_>>().join("")).collect();
    let mut cells=BTreeMap::new();
    for c in cell_re.captures_iter(&sheet){
        let Some(a)=cell_address.captures(&c[1]).map(|a|a[1].to_string())else{continue;};
        let t=cell_type.captures(&c[1]).map(|t|t[1].to_string()).unwrap_or_default();
        let v=value_re.captures(&c[2]).map(|v|v[1].to_string()).unwrap_or_default();
        let text=match t.as_str(){"s"=>v.parse::<usize>().ok().and_then(|i|strings.get(i)).cloned().unwrap_or_default(),"inlineStr"=>text_re.captures_iter(&c[2]).map(|a|a[1].to_string()).collect::<Vec<_>>().join(""),_=>v.clone()};
        let expr=form_re.captures(&c[2]).map(|f|f[1].chars().filter(|ch|!ch.is_whitespace()&&*ch!='$').collect::<String>().to_ascii_uppercase());
        let attrs=form_attrs.captures(&c[2]).map(|f|f[1].to_string()).unwrap_or_default();
        cells.insert(a,(text,v,expr,attrs));
    }
    let lookup=|key:&str|cells.get(key);
    let labels=["元件","数量","单价","总价"];
    let heads=labels.iter().enumerate().all(|(i,t)|lookup(&format!("{}1",(b'A'+i as u8)as char)).is_some_and(|c|c.0==*t));
    let data=[("R",2,3),("C",4,5),("LED",6,2),("Diode",3,7),("Switch",5,4)];
    let same_num=|s:&str,n:f64|s.parse::<f64>().is_ok_and(|v|(v-n).abs()<1e-6);
    let data_rows=data.iter().enumerate().filter(|(i,(name,q,p))|{
        let row=i+2;
        lookup(&format!("A{row}")).is_some_and(|c|c.0==*name)&&lookup(&format!("B{row}")).is_some_and(|c|same_num(&c.1,*q as f64))&&lookup(&format!("C{row}")).is_some_and(|c|same_num(&c.1,*p as f64))
    }).count();
    r.check("A1:C6 固定明细",heads&&data_rows==5,format!("表头正确：{heads}；{data_rows}/5 行名称、数量、单价一致（D1同时检查）"));
    // Excel may serialize copied formulas as a shared formula anchored at D2.
    let shared_id=lookup("D2").filter(|c|c.2.as_deref()==Some("B2*C2")&&c.3.contains("t=\"shared\"")&&c.3.contains("ref=\"D2:D6\"")).and_then(|c|share_re.captures(&c.3).map(|m|m[1].to_string()));
    let mut formulas=0;let mut cached=0;let mut missing=0;
    for (i,(_,q,p)) in data.iter().enumerate(){
        let row=i+2;
        if let Some(c)=lookup(&format!("D{row}")) {
            let expected=format!("B{row}*C{row}");
            if c.2.as_deref()==Some(expected.as_str()) || (row>2&&c.2.is_none()&&c.3.contains("t=\"shared\"")&&shared_id.as_ref().is_some_and(|id|share_re.captures(&c.3).is_some_and(|m|&m[1]==id))) {formulas+=1;}
            if same_num(&c.1,(*q * *p)as f64){cached+=1;}
            if c.1.is_empty(){missing+=1;}
        }
    }
    r.check("D2:D6 对应行乘积公式",formulas==5,format!("{formulas}/5 行公式符合 B×C"));
    if missing>0 && cached+missing==5 {r.unknown("D2:D6 五个计算缓存值",format!("{cached}/5 值正确，{missing} 个无缓存"));}
    else {r.check("D2:D6 五个计算缓存值",cached==5,format!("{cached}/5 值对应 6、20、12、21、20"));}
    let relation_re=Regex::new(r"(?s)<Relationship\b([^>]*)>").unwrap();
    let rel_id=Regex::new(r#"\bId="([^"]+)""#).unwrap();
    let rel_target=Regex::new(r#"\bTarget="([^"]+)""#).unwrap();
    let rid=Regex::new(r#"\br:id="([^"]+)""#).unwrap();
    let drawing_re=Regex::new(r"(?s)<drawing\b([^>]*)>").unwrap();
    let chart_re=Regex::new(r"(?s)<(?:[A-Za-z0-9_]+:)?chart\b([^>]*)>").unwrap();
    let series_re=Regex::new(r"(?s)<(?:[A-Za-z0-9_]+:)?ser\b[^>]*>(.*?)</(?:[A-Za-z0-9_]+:)?ser>").unwrap();
    let cat_re=Regex::new(r"(?s)<(?:[A-Za-z0-9_]+:)?cat\b[^>]*>(.*?)</(?:[A-Za-z0-9_]+:)?cat>").unwrap();
    let val_re=Regex::new(r"(?s)<(?:[A-Za-z0-9_]+:)?val\b[^>]*>(.*?)</(?:[A-Za-z0-9_]+:)?val>").unwrap();
    let relation=|xml:&str,id:&str,kind:&str| -> Option<String> {
        relation_re.captures_iter(xml).find_map(|m|{
            let attrs=&m[1];
            if attrs.contains("TargetMode=\"External\"")||rel_id.captures(attrs).is_none_or(|a|&a[1]!=id){return None;}
            let target=rel_target.captures(attrs)?[1].to_string();
            let prefix=format!("../{kind}/");
            let absolute=format!("/xl/{kind}/");
            let name=target.strip_prefix(&prefix).or_else(||target.strip_prefix(&absolute))?;
            let stem=kind.strip_suffix('s').unwrap_or(kind);
            let number=name.strip_prefix(stem)?.strip_suffix(".xml")?;
            if number.is_empty()||!number.bytes().all(|b|b.is_ascii_digit()){return None;}
            Some(name.to_string())
        })
    };
    let linked_chart=(||{
        let sheet_rels=z.text("xl/worksheets/_rels/sheet1.xml.rels")?;
        let drawing_id=drawing_re.captures(&sheet).and_then(|m|rid.captures(&m[1]).map(|c|c[1].to_string()))?;
        let drawing_name=relation(&sheet_rels,&drawing_id,"drawings")?;
        let drawing=z.text(&format!("xl/drawings/{drawing_name}"))?;
        let drawing_rels=z.text(&format!("xl/drawings/_rels/{drawing_name}.rels"))?;
        let chart_id=chart_re.captures(&drawing).and_then(|m|rid.captures(&m[1]).map(|c|c[1].to_string()))?;
        let chart_name=relation(&drawing_rels,&chart_id,"charts")?;
        z.text(&format!("xl/charts/{chart_name}"))
    })();
    let good_chart=linked_chart.is_some_and(|xml|{
        let refer=|s:&str,range:&str|(s.contains("明细!")||s.contains("明细'!"))&&s.contains(range);
        xml.contains("barChart") && xml.contains("barDir") && xml.contains("val=\"col\"")
        && series_re.captures_iter(&xml).any(|m|{
            cat_re.captures(&m[1]).is_some_and(|c|refer(&c[1],"$A$2:$A$6"))
            && val_re.captures(&m[1]).is_some_and(|v|refer(&v[1],"$D$2:$D$6"))
        })
    });
    r.check("正确的柱形图与来源",good_chart,"检查 XLSX 图表相关关系、柱形方向、明细 A2:A6 与 D2:D6 引用");
}

fn workbook(r:&mut Rubric,id:usize,z:Option<Zip>) {
    let mut texts=Vec::new();
    let mut chart_count=0;let mut pivot=false;let mut slicer=false;let mut sheet_count=0;let mut names=String::new();
    let valid=z.as_ref().is_some_and(|z| z.has("[Content_Types].xml") && z.text("xl/workbook.xml").is_some() && z.count("xl/worksheets/sheet")>0);
    r.check("OOXML 工作簿",valid,if valid{"已验证 ZIP 目录和 workbook.xml CRC"}else{"指定 result.xlsx 缺失或无法解析"});
    if let Some(z)=z.filter(|_|valid) {
        names=z.text("xl/workbook.xml").unwrap_or_default();
        chart_count=z.valid_xml_count("xl/charts/chart");
        pivot=z.valid_xml_count("xl/pivotTables/pivotTable")>0;
        slicer=z.valid_xml_count("xl/slicers/slicer")>0 || z.valid_xml_count("xl/slicerCaches/slicerCache")>0;
        sheet_count=z.count("xl/worksheets/sheet");
        // Only read limited worksheet XMLs in this generated artifact.
        for n in z.entries.keys().filter(|n|n.starts_with("xl/worksheets/sheet")&&n.ends_with(".xml")).take(16) {
            if let Some(s)=z.text(n){texts.push(s);}
        }
    }
    let parsed=valid && !texts.is_empty() && texts.len()==sheet_count;
    let cell=Regex::new(r#"(?s)<c\b([^>]*)>(.*?)</c>"#).unwrap();
    let value=Regex::new(r"(?s)<v\b[^>]*>([^<]+)</v>").unwrap();
    let row=Regex::new(r"(?s)<row\b[^>]*>.*?</row>").unwrap();
    let formula=Regex::new(r"<f(?:\s|>)").unwrap();
    let mut values=Vec::<f64>::new();
    let mut max_rows=0;
    let mut formulas=0;
    let mut formulas_upper=String::new();
    let mut conditional=false;
    for s in &texts {
        max_rows=max_rows.max(row.find_iter(s).filter(|m|cell.is_match(m.as_str())&&value.is_match(m.as_str())).count());
        formulas+=formula.find_iter(s).count();
        conditional|=s.contains("<conditionalFormatting");
        formulas_upper.push_str(&s.to_ascii_uppercase());
        for c in cell.captures_iter(s) {
            let attrs=&c[1];
            if ["t=\"s\"","t=\"b\"","t=\"str\"","t=\"e\"","t=\"inlineStr\""].iter().any(|t|attrs.contains(t)){continue;}
            if let Some(v)=value.captures(&c[2]).and_then(|c|c[1].parse::<f64>().ok()).filter(|v|v.is_finite()){values.push(v);}
        }
    }
    let min_rows=match id{3=>5,4=>25,11=>24,12=>24,13=>72,14=>360,15=>30,_=>1};
    let row_detail=format!("单表最大含值的行数 {max_rows}，要求至少 {min_rows}；不证明每行数据正确");
    let formula_detail=format!("读取到 {formulas} 个公式标签");
    if parsed {
        r.check("数据行数下限",max_rows>=min_rows,row_detail);
        r.check("可编辑工作表公式",formulas>0,formula_detail);
    } else {
        r.unknown("数据行数下限",row_detail);
        r.unknown("可编辑工作表公式",formula_detail);
    }
    let charts=if matches!(id,13|14){2}else{1};
    r.check("图表结构数量",valid&&chart_count>=charts,format!("图表 XML {chart_count}，要求至少 {charts}；不评价样式/图例"));
    if matches!(id,12|15){r.check("数据透视表结构",valid&&pivot,"ZIP 中具有独立透视表 XML");}
    if id==15 {r.check("切片器结构",valid&&slicer,"ZIP 中具有切片器或切片器缓存；不证明联动");}
    if matches!(id,11|14) {
        let f=if id==11{"SUMIFS"}else{"SUMPRODUCT"};
        let detail=format!("查找 {f}；未证明参数正确");
        if parsed{r.check("指定公式函数",formulas_upper.contains(f),detail);}else{r.unknown("指定公式函数",detail);}
    }
    if matches!(id,11|15) {
        if parsed{r.check("条件格式结构",conditional,"存在 conditionalFormatting 元素，视觉效果待核验");}
        else{r.unknown("条件格式结构","无法完整读取工作表");}
    }
    if id==13 {r.check("三个指定工作表",valid&&sheet_count>=3&&["原始数据","计算分析","波形图"].iter().all(|n|names.contains(n)),format!("工作表 XML {sheet_count}，名称检查"));}
    let targets:&[f64]=match id{11=>&[2160.0],12=>&[729.0,1329.0,1929.0,2529.0,6516.0],13=>&[229.81,398.04],14=>&[100.0,10.0,5.0,71.15,11.18],15=>&[2190.0],_=>&[]};
    if !targets.is_empty() {
        let found=targets.iter().filter(|t|values.iter().any(|v|(v-**t).abs()<=0.025 || (id==14&&(**t-11.18).abs()<1e-8&&(v-0.1118).abs()<0.00025))).count();
        r.seen("目标缓存数值可见",parsed&&found==targets.len(),format!("发现 {found}/{} 个目标数值；未证明对应单元格、公式或语义",targets.len()));
    }
    r.unknown("全部原题数值、语义及交互验收","原始数据对应关系、公式数值、图表内容、参数联动与视觉排版需要进一步核验");
}

/// Fixed rubric size, including checks that may require later human review.
pub(super) fn criteria_count(id:usize)->usize {
    match id {1|2|5=>3,3|4=>5,6|7|9=>2,8=>4,10|12|13|14=>7,11=>8,15=>9,_=>1}
}

pub(super) fn assess(id:usize,dir:&Path)->Assessment {
    let mut r=Rubric::new();
    match id {
        1=>{
            let text=read(dir,"square.txt",32*1024).and_then(|b|String::from_utf8(b).ok());
            r.check("平方表文件已保存",text.is_some(),"指定 UTF-8 square.txt；只读取此文件");
            if let Some(t)=text {
                let lines:Vec<_>=t.trim_start_matches('\u{feff}').lines().filter(|l|!l.trim().is_empty()).collect();
                r.check("恰好20行",lines.len()==20,format!("实际 {} 行",lines.len()));
                let correct=lines.iter().enumerate().filter(|(i,l)|{
                    let cells:Vec<_>=l.trim().split(',').map(|v|v.trim().parse::<usize>().ok()).collect();
                    let n=i+1; n<=20 && cells==[Some(n),Some(n*n)]
                }).count();
                r.check("20组平方数正确且顺序一致",correct==20&&lines.len()==20,format!("{correct}/20 行符合 i,i²"));
            }else{
                r.unknown("恰好20行","文件缺失，不能检查");
                r.unknown("20组平方数正确且顺序一致","文件缺失，不能检查");
            }
        }
        2=>{
            let folders=["硬件","固件","文档"];
            let dirs=safe_dir(dir)&&dir.parent().is_some_and(safe_dir)&&folders.iter().all(|n|safe_dir(&dir.join(n)));
            r.check("三个独立子目录",dirs,"指定目录内硬件、固件、文档");
            let z=read(dir,"folders.zip",FILE_MAX).and_then(Zip::parse);
            r.check("新 ZIP 压缩包",z.is_some(),"仅解析指定 folders.zip");
            if let Some(z)=z{
                let ok=folders.iter().all(|n|z.content(&format!("{n}/")).is_some_and(|v|v.is_empty()));
                r.check("ZIP 内三目录条目",ok,"归档目录名逐项检查");
            }else{r.unknown("ZIP 内三目录条目","压缩包缺失或不可解析");}
        }
        3=>exact_excel(&mut r,read(dir,"result.xlsx",FILE_MAX).and_then(Zip::parse)),
        4|11..=15=>workbook(&mut r,id,read(dir,"result.xlsx",FILE_MAX).and_then(Zip::parse)),
        5=>{
            let z=read(dir,"result.pptx",FILE_MAX).and_then(Zip::parse);
            let ok=z.as_ref().is_some_and(|z|z.text("ppt/presentation.xml").is_some()&&z.has("[Content_Types].xml"));
            r.check("可解析 PPTX 文件",ok,"验证 presentation.xml CRC");
            let count=z.as_ref().map_or(0,|z|z.valid_xml_count("ppt/slides/slide"));
            r.check("三页幻灯片",ok&&count==3,format!("发现 {count} 个 slide XML"));
            r.unknown("封面、参数表、系统框图及排版","不把幻灯片数量当作内容或视觉验收");
        }
        6|7|9=>{
            let b=read(dir,"result.blend",FILE_MAX);
            let ok=b.as_ref().is_some_and(|b|b.len()>32&&b.starts_with(b"BLENDER"));
            r.check("未压缩 Blender 原生文件",ok,"检查指定文件的 Blender 签名，不宣称几何有效");
            r.unknown("尺寸、实体、孔、圆角/同轴/分度及拓扑","需要 Blender 几何测量；仅凭文件签名不能验收");
        }
        8|10=>{
            let sch=read(dir,"result.kicad_sch",XML_MAX as u64).and_then(|b|String::from_utf8(b).ok());
            let valid=sch.as_ref().is_some_and(|s|s.trim_start().starts_with("(kicad_sch"));
            r.check("KiCad 原生原理图",valid,"检查指定 result.kicad_sch 格式签名");
            let part=if id==8{"AMS1117"}else{"RP2040"};
            r.seen("关键器件文本可见",valid&&sch.as_ref().is_some_and(|s|s.contains(part)),format!("查找 {part}；不能证明器件、连接及供电正确"));
            if id==10{
                let pcb=read(dir,"result.kicad_pcb",FILE_MAX).and_then(|b|String::from_utf8(b).ok());
                let valid=pcb.as_ref().is_some_and(|s|s.trim_start().starts_with("(kicad_pcb"));
                r.check("KiCad 原生 PCB",valid,"检查指定 result.kicad_pcb 格式签名");
                r.seen("存在走线结构",valid&&pcb.as_ref().is_some_and(|s|s.contains("(segment")),"不能证明网络连通、层数、电气规则或制造质量");
                r.seen("DRC 报告已导出",read(dir,"drc.rpt",XML_MAX as u64).is_some_and(|b|!b.is_empty()),"仅验证报告存在，未解析最终违规数");
            }
            r.seen("ERC 报告已导出",read(dir,"erc.rpt",XML_MAX as u64).is_some_and(|b|!b.is_empty()),"仅验证报告存在，未解析最终违规数");
            r.unknown("电路功能、针序、网络及规则检查结果","需进一步检查原理图与 ERC/DRC 内容");
        }
        _=>r.unknown("未支持","无内置验收规则")
    }
    let a=r.finish();
    debug_assert_eq!(a.total,criteria_count(id));
    a
}

#[cfg(test)]
mod tests {
    use super::*;
    fn add16(v:&mut Vec<u8>,n:u16){v.extend(n.to_le_bytes())}
    fn add32(v:&mut Vec<u8>,n:u32){v.extend(n.to_le_bytes())}
    fn zip(entries:&[(&str,&[u8])])->Vec<u8>{zip_with(entries,false)}
    fn zip_with(entries:&[(&str,&[u8])],deflated:bool)->Vec<u8>{
        use std::io::Write;
        let mut b=vec![];let mut cd=vec![];
        for (name,body) in entries {
            let off=b.len() as u32;let n=name.len() as u16;let len=body.len() as u32;let crc=crc32fast::hash(body);
            let data=if deflated{let mut def=flate2::write::DeflateEncoder::new(vec![],flate2::Compression::default());def.write_all(body).unwrap();def.finish().unwrap()}else{body.to_vec()};
            let comp=data.len() as u32;
            let method=if deflated{8}else{0};
            add32(&mut b,0x04034b50);for x in [20,0x800,method,0,0]{add16(&mut b,x)}for x in [crc,comp,len]{add32(&mut b,x)}add16(&mut b,n);add16(&mut b,0);b.extend(name.as_bytes());b.extend(data);
            add32(&mut cd,0x02014b50);for x in [20,20,0x800,method,0,0]{add16(&mut cd,x)}for x in [crc,comp,len]{add32(&mut cd,x)}for x in [n,0,0,0,0]{add16(&mut cd,x)}add32(&mut cd,0);add32(&mut cd,off);cd.extend(name.as_bytes());
        }
        let offset=b.len() as u32;let len=cd.len() as u32;b.extend(cd);add32(&mut b,0x06054b50);
        add16(&mut b,0);add16(&mut b,0);add16(&mut b,entries.len() as u16);add16(&mut b,entries.len() as u16);add32(&mut b,len);add32(&mut b,offset);add16(&mut b,0);
        b
    }
    #[test] fn real_file_rubrics_distinguish_pass_fail_and_partial() {
        let root=new_suite_dir(888).unwrap();
        let d=case_dir(&root,1).unwrap();
        assert_eq!(assess(1,&d).status,"fail");
        fs::write(d.join("square.txt"),(1..=20).map(|i|format!("{i},{}\n",i*i)).collect::<String>()).unwrap();
        let report=assess(1,&d);assert_eq!((report.status,report.passed,report.total),("pass",3,3));
        fs::write(d.join("square.txt"),"1,99\n").unwrap();assert_eq!(assess(1,&d).status,"fail");
        let d=case_dir(&root,2).unwrap();
        for n in ["硬件","固件","文档"]{fs::create_dir(d.join(n)).unwrap();}
        fs::write(d.join("folders.zip"),zip(&[("硬件/",b""),("固件/",b""),("文档/",b"")])).unwrap();
        assert_eq!(assess(2,&d).status,"pass");
        let d=case_dir(&root,5).unwrap();
        fs::write(d.join("result.pptx"),zip(&[("[Content_Types].xml",b"<Types/>"),("ppt/presentation.xml",b"<p/>"),("ppt/slides/slide1.xml",b"<p/>"),("ppt/slides/slide2.xml",b"<p/>"),("ppt/slides/slide3.xml",b"<p/>")])).unwrap();
        let report=assess(5,&d);assert_eq!((report.status,report.passed,report.unverified),("needs_validation",2,1));
        fs::remove_dir_all(root).unwrap();
    }
    #[test] fn bounded_archive_rejects_bad_crc_and_truncation() {
        let b=zip(&[("file.xml",b"content")]);
        assert_eq!(Zip::parse(b.clone()).unwrap().text("file.xml").as_deref(),Some("content"));
        let mut corrupt=b.clone();corrupt[39]=b'X';assert!(Zip::parse(corrupt).unwrap().text("file.xml").is_none());
        assert!(Zip::parse(b[..b.len()-2].to_vec()).is_none());
    }
    fn excel_fixture(wrong_formula:bool,with_chart:bool)->Vec<u8>{
        let mut sheet=String::from("<worksheet><sheetData><row>");
        for (i,n) in ["元件","数量","单价","总价"].iter().enumerate(){sheet+=&format!("<c r=\"{}1\" t=\"inlineStr\"><is><t>{n}</t></is></c>",(b'A'+i as u8) as char);}
        sheet+="</row>";
        for (i,(n,q,p)) in [("R",2,3),("C",4,5),("LED",6,2),("Diode",3,7),("Switch",5,4)].into_iter().enumerate(){
            let r=i+2;let op=if wrong_formula&&r==3{"+"}else{"*"};
            sheet+=&format!("<row><c r=\"A{r}\" t=\"inlineStr\"><is><t>{n}</t></is></c><c r=\"B{r}\"><v>{q}</v></c><c r=\"C{r}\"><v>{p}</v></c><c r=\"D{r}\"><f>B{r}{op}C{r}</f><v>{}</v></c></row>",q*p);
        }
        sheet+="</sheetData><drawing r:id=\"rId1\"/></worksheet>";
        let mut files:Vec<(&str,&[u8])>=vec![
            ("[Content_Types].xml",b"<Types/>"),
            ("xl/workbook.xml","<workbook><sheets><sheet name=\"明细\"/></sheets></workbook>".as_bytes()),
            ("xl/worksheets/sheet1.xml",sheet.as_bytes()),
            ("xl/worksheets/_rels/sheet1.xml.rels",b"<Relationships><Relationship Id=\"rId1\" Target=\"../drawings/drawing1.xml\"/></Relationships>"),
            ("xl/drawings/drawing1.xml",b"<drawing><c:chart r:id=\"rId1\"/></drawing>"),
            ("xl/drawings/_rels/drawing1.xml.rels",b"<Relationships><Relationship Id=\"rId1\" Target=\"../charts/chart1.xml\"/></Relationships>"),
        ];
        if with_chart{files.push(("xl/charts/chart1.xml","<c:chartSpace><c:barChart><c:barDir val=\"col\"/><c:ser><c:cat><c:f>明细!$A$2:$A$6</c:f></c:cat><c:val><c:f>明细!$D$2:$D$6</c:f></c:val></c:ser></c:barChart></c:chartSpace>".as_bytes()));}
        zip_with(&files,true)
    }
    #[test] fn deflated_excel_exact_standard_checks_fail_missing_chart_or_wrong_formula(){
        let root=new_suite_dir(889).unwrap();let d=case_dir(&root,3).unwrap();
        for (wrong,chart,expected) in [(false,true,"pass"),(true,true,"fail"),(false,false,"fail")]{
            std::fs::write(d.join("result.xlsx"),excel_fixture(wrong,chart)).unwrap();
            let a=assess(3,&d);assert_eq!(a.status,expected,"{a:?}");
            if expected=="pass"{assert_eq!(a.passed,a.total);assert_eq!(a.unverified,0);}
        }
        std::fs::remove_dir_all(root).unwrap();
    }

}
