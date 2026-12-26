//! All expensive projections operate on an immutable index off the UI thread.
use crate::model::{Index,Metric};
use std::collections::HashSet;
use std::cmp::Ordering;
use std::sync::atomic::{AtomicBool,Ordering::Relaxed};

#[derive(Copy,Clone,Debug,PartialEq,Eq,Default)]
pub enum Column{
    Name, #[default] Value, Share, Files, Dirs, Modified, Path, Logical, Allocated, Unique, Ads, Type, Attr,
    System, Total, Free, Fill, Cause, Delta, Before, Change
}

#[derive(Clone,Debug,Default,PartialEq,Eq)]
pub enum Mode {#[default] Tree,Largest}

#[derive(Clone,Debug)]
pub struct View{
    pub focus:u32,
    pub mode:Mode,
    pub expanded:HashSet<u32>,
    pub sort:Column,
    pub desc:bool,
    pub metric:Metric,
    pub selected:Vec<u32>,
    pub top:i32,
}
impl Default for View{
    fn default()->Self{
        Self{focus:0,mode:Mode::Tree,expanded:HashSet::new(),sort:Column::Value,desc:true,
        metric:Metric::Unique,selected:vec![],top:0}
    }
}
#[derive(Copy,Clone,Debug,Default)]
pub struct Row{pub key:u32,pub depth:u32}

#[derive(Default,Debug)]
pub struct ResultSet{
    pub rows:Vec<Row>,
}

pub fn extension(index:&Index,id:u32)->String{
    let name=index.name(id);
    if let Some(pos)=name.iter().rposition(|&x|x==46) && pos>0 && pos+1<name.len(){
        return String::from_utf16_lossy(&name[pos..]).to_lowercase();
    }
    String::new()
}

fn compare(index:&Index,v:&View,a:u32,b:u32)->Ordering{
    let (x,y)=(index.node(a),index.node(b));
    let value=|id|index.node(id).value(v.metric);
    let ord=match v.sort {
        Column::Name=>index.name(a).cmp(index.name(b)),
        Column::Files=>x.files.cmp(&y.files),
        Column::Dirs=>x.dirs.cmp(&y.dirs),
        Column::Modified=>x.modified.cmp(&y.modified),
        Column::Path=>index.path(a).cmp(&index.path(b)),
        Column::Logical=>x.logical.cmp(&y.logical),
        Column::Allocated=>x.allocated.cmp(&y.allocated),
        Column::Unique=>x.unique.cmp(&y.unique),
        Column::Ads=>x.ads.cmp(&y.ads),
        Column::Attr=>x.attr.cmp(&y.attr),
        Column::Type=>extension(index,a).cmp(&extension(index,b)),
        Column::Share=>{
            let (da,db)=(value(x.parent),value(y.parent));
            (da!=0).cmp(&(db!=0)).then_with(||(u128::from(value(a))*u128::from(db)).cmp(&(u128::from(value(b))*u128::from(da))))
        }
        _=>value(a).cmp(&value(b)),
    };
    (if v.desc{ord.reverse()}else{ord})
      .then_with(||index.name(a).cmp(index.name(b)))
      .then_with(||a.cmp(&b))
}

pub fn query(index:&Index,view:&View,cancel:&AtomicBool)->Result<ResultSet,String>{
    let mut result=ResultSet::default();
    let sort=|rows:&mut [Row]|rows.sort_unstable_by(|a,b|compare(index,view,a.key,b.key));
    if view.mode==Mode::Tree{
        let mut stack=Vec::new();
        let add=|id,depth,stack:&mut Vec<Row>|{
            let start=stack.len();
            stack.extend(index.children(id).map(|key|Row{key,depth}));
            sort(&mut stack[start..]);stack[start..].reverse();
        };
        add(view.focus,0,&mut stack);
        while let Some(row)=stack.pop(){
            if cancel.load(Relaxed){return Err("Abgebrochen".into())}
            if view.expanded.contains(&row.key){
                add(row.key,row.depth+1,&mut stack);
            }
            result.rows.push(row);
        }
    }else{
        for key in index.descendants(view.focus){
            if cancel.load(Relaxed){return Err("Abgebrochen".into())}
            if !index.node(key).is_dir(){result.rows.push(Row{key,depth:0});}
        }
        sort(&mut result.rows);
    }
    Ok(result)
}
