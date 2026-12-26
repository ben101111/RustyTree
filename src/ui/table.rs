use super::*;
use Column::*;

impl App{
    pub fn layout(&mut self){
        let area=rect(self.window);
        let width=area.right;
        let h=self.px(32);
        let gap=self.px(6);
        let mut x=self.px(10);
        let mut visible=vec![LIST,super::PATH,STATUS];
        let mut button=|id,w:i32,y:i32,x:&mut i32|{
            place(self.ctl(id),*x,y,self.px(w),h);
            *x+=self.px(w)+gap;
            visible.push(id);
        };
        let y=gap;
        if !self.home {
            button(BACK,34,y,&mut x);button(FORWARD,34,y,&mut x);button(UP,34,y,&mut x);
        }
        let path_right=width-self.px(if self.home{288}else{193});
        place(self.ctl(super::PATH),x,y+self.px(2),path_right-x,h-self.px(4));
        x=path_right+gap;
        if self.home{
            button(BROWSE,112,y,&mut x);button(GO,107,y,&mut x);
        }else{button(METRIC,137,y,&mut x);}
        button(MENU,44,y,&mut x);
        let mut top=y+h+gap;
        if !self.home{
            x=self.px(10);
            if self.scanning{
                button(PAUSE,100,top,&mut x);button(STOP,100,top,&mut x);
            }else{
                button(TREE,83,top,&mut x);button(LARGEST,128,top,&mut x);
                button(REFRESH,107,top,&mut x);
            }
            top+=h+gap;
        }
        for &(id,_) in BUTTONS{if !visible.contains(&id){show(self.ctl(id),false)}}
        place(self.list(),0,top,width,area.bottom-top-h);
        place(self.ctl(STATUS),0,area.bottom-h,width,h);
        let usable=width-self.px(21);
        let mut cols=if self.home{vec![(System,100),(Total,118),(Free,118),(Fill,180)]}
        else if self.view.mode==Mode::Largest{vec![(Value,130),(Path,300),(Modified,153)]}
        else{vec![(Value,140),(Share,145),(Files,94),(Modified,153)]};
        let mut rest=usable-cols.iter().map(|(_,w)|self.px(*w)).sum::<i32>();
        while rest<self.px(195) && cols.len()>1{
            if let Some((_,w))=cols.pop(){rest+=self.px(w);}
        }
        let mut columns=vec![(Name,rest.max(40))];
        columns.extend(cols.into_iter().map(|(c,w)|(c,self.px(w))));
        self.set_columns(columns);
        invalidate(self.window);
    }
    pub fn title(&self,column:Column)->&'static str{
        match column{
            Name=>if self.home{"Laufwerk"}else{"Name"},
            Value=>self.view.metric.label(),Share=>"Im Ordner",Files=>"Dateien",Dirs=>"Ordner",
            Modified=>"Geändert (UTC)",Path=>"Speicherort",Logical=>"Größe",Allocated=>"Belegt",Unique=>"Eindeutig",
            Ads=>"ADS",Type=>"Dateityp",Attr=>"Attribute",System=>"Dateisystem",Total=>"Kapazität",Free=>"Frei",Fill=>"Belegung",
            Cause=>"Ursache und Auswirkung",Delta=>"Differenz",Before=>"Vorher",Change=>"Änderung",
        }
    }
    pub fn set_columns(&mut self,columns:Vec<(Column,i32)>){
        let w=self.list();
        send(w,WM_SETREDRAW,0,0);
        for _ in 0..self.columns.len(){send(w,LVM_DELETECOLUMN,0,0);}
        self.columns=columns;
        for (i,&(col,width)) in self.columns.iter().enumerate(){
            let mut s=self.title(col).to_string();
            if col==self.view.sort && !self.home && !self.scanning{s.push_str(if self.view.desc{"  ↓"}else{"  ↑"});}
            let mut text=wide(s);
            let format=match col{Name|Path|System|Cause|Change|Type=>LVCFMT_LEFT,_=>LVCFMT_RIGHT};
            let column=LVCOLUMNW{mask:LVCF_FMT|LVCF_TEXT|LVCF_WIDTH|LVCF_SUBITEM,fmt:format,cx:width,pszText:text.as_mut_ptr(),iSubItem:i as i32,..Default::default()};
            send(w,LVM_INSERTCOLUMNW,i,(&raw const column) as isize);
        }
        send(w,WM_SETREDRAW,1,0);
        invalidate(w);
    }
    pub fn cell(&self,row:usize,col:Column)->String{
        let size=|n|bytes(n,self.exact);
        if self.home{
            let Some(d)=self.disks.get(row)else{return String::new()};
            let Some(v)=d.info.as_ref()else{
                return match col{
                    Name=>d.root.clone(),
                    System=>if d.remote{"Netzlaufwerk"}else if d.waiting{"Prüfe …"}else{"Nicht bereit"}.into(),
                    _=>"—".into()
                }
            };
            return match col{
                Name=>format!("{}  {}",d.root,v.label),
                System=>v.fs.clone(), Total=>size(v.total),Free=>size(v.free),Fill=>share(v.total.saturating_sub(v.free),v.total),
                _=>String::new()
            }
        }
        if self.scanning{
            let Some(p)=self.progress.rows.get(row)else{return String::new()};
            return match col{Name=>p.name.clone(),Value=>size(p.logical),Files=>number(p.files as u64),Modified=>date(p.modified),
                Share=>share(p.logical,self.progress.logical),_=>String::new()}
        }
        let Some(i)=self.index.as_deref()else{return String::new()};
        let Some(row)=self.result.rows.get(row)else{return String::new()};
        let id=row.key;
        let n=i.node(id);
        let measure=|metric:Metric|if n.known(metric){
            let mut s=size(n.value(metric));
            if n.incomplete(){s.push_str(" *")}
            s
        }else{"—".to_string()};
        match col{
            Name=>{
                let mut s="    ".repeat(row.depth.min(25) as usize);
                if n.first!=NONE && self.view.mode==Mode::Tree{s.push_str(if self.view.expanded.contains(&id){"⌄  "}else{"›  "});}
                s.push_str(&i.title(id));
                if n.owner!=id{s.push_str("  ·  Hardlink");}
                if !i.kind(id).is_empty(){s.push_str("  ·  ");s.push_str(i.kind(id));}
                s
            }
            Value=>measure(self.view.metric),Logical=>measure(Metric::Logical),Allocated=>measure(Metric::Allocated),
            Unique=>measure(Metric::Unique),Ads=>if n.ads_known(){size(n.ads)}else{"—".into()},
            Files=>number(n.files as u64),Dirs=>number(n.dirs as u64),Modified=>date(n.modified),
            Path=>i.path(n.parent).display().to_string(),
            Share=>if n.known(self.view.metric){share(n.value(self.view.metric),i.node(n.parent).value(self.view.metric))}else{"—".into()},
            Attr=>format!("0x{:04X}",n.attr),Type=>if n.is_dir(){"Ordner".into()}else{query::extension(i,id)},
            _=>String::new()
        }
    }
    pub fn sort(&mut self,col:usize){
        if self.scanning || self.home{return}
        let Some(&(sort,_))=self.columns.get(col)else{return};
        let mut s=self.state();
        s.desc=if s.sort==sort{!s.desc}else{!matches!(sort,Name|Path|Type)};
        s.sort=sort;self.navigate(s,false);
    }
    pub fn click(&mut self,row:usize,x:i32){
        if self.home{
            if let Some(d)=self.disks.get(row){caption(self.ctl(super::PATH),&d.root);}
        }else if !self.scanning && self.view.mode==Mode::Tree && let Some(r)=self.result.rows.get(row)
            && x<self.px(27+16*r.depth.min(25) as i32){
            self.toggle(r.key);
        }
    }
}
