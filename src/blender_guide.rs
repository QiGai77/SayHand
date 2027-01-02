//! Factual Blender keymap reference and bounded, context-aware prompt retrieval.
//! Neither the reference nor the workflow packs execute scripts or desktop input.
const INDEX: &str = include_str!("../defaults/operation-profiles/blender/keymap.tsv");
const RECIPES: &str = include_str!("../defaults/operation-profiles/blender/recipes.md");
const ALL: &str = "4.5,5.0,5.1,5.2,5.3";

#[derive(Clone, Copy)]
struct Pack { id: &'static str, terms: &'static [&'static str], facts: &'static [(&'static str,&'static str)] }
const PACKS:&[Pack]=&[
    Pack{id:"bracket",terms:&["支架","双耳","铰链","耳板","bracket","hinge","lug"],facts:&[("Object Mode","object.duplicate_move"),("Mesh","mesh.bevel")]},
    Pack{id:"symmetric-flange",terms:&["法兰","分度圆","均布","圆周阵列","螺栓孔","flange","bolt circle","radial array"],facts:&[("3D View","view3d.view_axis"),("Object Mode","object.duplicate_move")]},
    Pack{id:"gear",terms:&["齿轮","齿数","齿形","齿条","gear","teeth","involute"],facts:&[("Object Mode","object.duplicate_move"),("3D View","view3d.localview")]},
    Pack{id:"holes-boolean",terms:&["孔","布尔","镂空","开槽","通孔","cutter","hole","boolean","slot"],facts:&[("Object Mode","object.duplicate_move"),("3D View","view3d.toggle_xray")]},
    Pack{id:"mechanical-base",terms:&["底座","底板","圆角","倒角","长方体","尺寸","精确","base","plate","bevel","fillet","dimension","precision"],facts:&[("Mesh","mesh.bevel"),("3D View","view3d.view_selected")]},
    Pack{id:"topology-qa",terms:&["非流形","拓扑","闭合","实体","内面","法线","连通","non-manifold","manifold","topology","watertight","normals"],facts:&[("Mesh","mesh.normals_make_consistent"),("Mesh","mesh.select_non_manifold")]},
    Pack{id:"uv",terms:&["uv","展开","贴图坐标","seam","unwrap","island"],facts:&[("UV Editor","transform.translate"),("UV Editor","uv.select_all")]},
    Pack{id:"nodes-material",terms:&["节点","材质","几何节点","着色器","合成","shader","material","node","geometry nodes","compositor"],facts:&[("Node Editor","node.duplicate_move"),("Node Editor","node.mute_toggle")]},
    Pack{id:"animation",terms:&["动画","关键帧","骨骼","曲线编辑器","animation","keyframe","rig","graph editor","nla","bake"],facts:&[("Graph Editor","graph.duplicate_move"),("Graph Editor","graph.view_selected")]},
    Pack{id:"sculpt-curve-render",terms:&["雕刻","曲线","渲染","摄像机","灯光","sculpt","curve","render","camera"],facts:&[("3D View","view3d.view_camera"),("Window","render.render")]},
];
fn term(text:&str, needle:&str)->bool {
    if needle.is_ascii() && !needle.contains(' ') && !needle.contains('-') {text.split(|c:char|!c.is_ascii_alphanumeric()).any(|p|p==needle)} else {text.contains(needle)}
}
fn mask(text:&str)->u16 {
    let text=text.to_lowercase();
    PACKS.iter().enumerate().fold(0,|acc,(i,p)|if p.terms.iter().any(|w|term(&text,w)){acc|(1u16<<i)}else{acc})
}
fn recipe(id:&str)->Option<&'static str>{
    let marker=format!("\n## {id}\n");
    let tail=RECIPES.split_once(&marker)?.1;
    Some(tail.split("\n## ").next()?.trim())
}
#[derive(Clone, Copy)]
struct Binding { versions:&'static str, context:&'static str, event:&'static str, operator:&'static str, properties:&'static str }
fn bindings()->impl Iterator<Item=Binding>{INDEX.lines().skip(1).filter_map(|l|{let mut fields=l.splitn(6,'\t');let versions=fields.next()?;let context=fields.next()?;let _editor=fields.next()?;let event=fields.next()?;let operator=fields.next()?;let properties=fields.next()?;Some(Binding{versions,context,event,operator,properties})})}
fn fact(ctx:&str, operator:&str)->Option<String>{
    // Prefer an unchanged desktop keyboard PRESS binding, never a mouse/gesture or modal alias.
    let b=bindings().filter(|b|b.versions==ALL&&b.context==ctx&&b.operator==operator&&b.event.contains("\"value\":\"PRESS\"")&&!b.event.contains("MOUSE")&&!b.event.contains("NDOF")).min_by_key(|b| ["\"ctrl\":true","\"alt\":true","\"shift\":true","\"oskey\":true"].iter().filter(|m|b.event.contains(**m)).count())?;
    Some(format!("{} | {} | {} {}",b.context,b.operator,b.event,b.properties))
}

fn explicit_operators(text:&str)->Vec<String>{
    let namespaces=["mesh","object","transform","uv","node","view3d","graph","anim","curve","sculpt","render","wm","outliner","nla","sequencer","image","pose","armature"];
    let lower=text.to_ascii_lowercase();
    let mut result=Vec::new();
    for token in lower.split(|c:char| !(c.is_ascii_alphanumeric()||c=='_'||c=='.')){
        if token.len()>64 {continue;}
        if let Some((ns,op))=token.trim_matches('.').split_once('.') && namespaces.contains(&ns) && !op.is_empty() && !op.contains('.') {
            let name=format!("{ns}.{op}");
            if !result.contains(&name){result.push(name);}
            if result.len()>=4 {break;}
        }
    }
    result
}

/// On a new context or when the task introduces a new domain, include only the
/// most relevant two packs. No network, no extra inference and no unbounded index dump.
pub fn delta(heard:&str,previous:Option<&str>)->String{
    let wanted=mask(heard);
    let old=previous.map_or(0,mask);
    let changed=wanted & !old;
    let old_ops=previous.map_or_else(Vec::new,explicit_operators);
    let ops=explicit_operators(heard).into_iter().filter(|op|!old_ops.contains(op)).collect::<Vec<_>>();
    if changed==0&&ops.is_empty(){return String::new();}
    let chosen=PACKS.iter().enumerate().filter(|(i,_)|changed&(1u16<<*i)!=0).take(2);
    let mut out=String::from("\n[Blender task-specific fast workflow; verify editor and mode]\n");
    let mut n=0;
    for (_,pack) in chosen{
        if let Some(text)=recipe(pack.id){out.push_str(text);out.push('\n');}
        for &(ctx,op) in pack.facts{
            if n>=3{break;}
            if let Some(row)=fact(ctx,op){out.push_str("Factory keymap: ");out.push_str(&row);out.push('\n');n+=1;}
        }
    }
    for op in ops {
        let exact=bindings().filter(|b|b.operator==op&&b.event.contains("\"value\":\"PRESS\"")&&!b.event.contains("MOUSE")).take(2);
        for b in exact {out.push_str(&format!("Exact operator binding (versions {}): {} | {} | {} {}\n",b.versions,b.context,b.operator,b.event,b.properties));}
    }
    if out.len()>2600 {let mut at=2600;while !out.is_char_boundary(at){at-=1;}out.truncate(at);if let Some(last)=out.rfind('\n'){out.truncate(last+1);}}
    out
}

/// Offline CLI reference. The full index includes all default keymap rows, with
/// editor, modal context, event/qualifiers, operator and version membership.
pub fn all()->&'static str{INDEX}
pub fn lookup(query:&str,version:Option<&str>,limit:usize)->Vec<&'static str>{
    let q=query.to_ascii_lowercase();
    INDEX.lines().skip(1).filter(|line|{
        if let Some(v)=version && !line.split('\t').next().unwrap_or_default().split(',').any(|x|x==v){return false;}
        let s=line.to_ascii_lowercase();q.split_whitespace().all(|w|s.contains(w))
    }).take(limit).collect()
}
pub fn supported(version:&str)->bool{ALL.split(',').any(|v|v==version)}

#[cfg(test)]
mod tests{
    use super::*;
    #[test] fn blender_guide_complete_versioned_reference(){
        let rows=bindings().collect::<Vec<_>>();assert_eq!(rows.len(),3472);
        for version in ALL.split(','){assert!(rows.iter().filter(|b|b.versions.split(',').any(|v|v==version)).count()>=2900);}
        assert!(lookup("view3d.view_axis NUMPAD_1 FRONT",Some("4.5"),8).iter().any(|r|r.contains("3D View")));
        assert!(lookup("Mesh mesh.bevel",Some("5.3"),8).iter().any(|r|r.contains("EDGES")));
        assert!(lookup("wm.search_menu F3",None,8).iter().any(|r|r.contains("Window")));
    }
    #[test] fn blender_guide_only_selected_context_and_added_intent(){
        let task="用Blender设计双耳铰链支架和通孔";let p=delta(task,None);
        assert!(p.contains("first ear")&&p.contains("Boolean")&&!p.contains("UV Editor"));
        assert!(p.len()<=2600);assert!(delta(task,Some(task)).is_empty());
        let uv=format!("{task} 然后 UV 展开");let q=delta(&uv,Some(task));assert!(q.contains("Pack Islands")&&!q.contains("first ear"));
        assert!(delta("打开Blender",None).is_empty());
        assert!(!delta("gearbox",None).contains("tooth"));
        assert!(delta("执行 mesh.inset",None).contains("Exact operator binding"));
        assert!(delta("执行 mesh.inset",Some("执行 mesh.inset")).is_empty());
    }
}
