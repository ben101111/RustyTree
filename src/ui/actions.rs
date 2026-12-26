use super::*;
impl App{
    pub fn open(&mut self,row:Option<usize>){
        if self.home{
            let path=if let Some(row)=row && let Some(d)=self.disks.get(row){
                PathBuf::from(&d.root)
            }else{PathBuf::from(value(self.ctl(PATH)))};
            self.begin(path,None);
            return
        }
        let Some(index)=self.index.as_deref()else{return};
        if self.scanning{return}
        let Some(&row)=row.or_else(||self.selection().first().copied()).and_then(|i|self.result.rows.get(i))else{return};
        let n=index.node(row.key);
        if n.skipped(){self.error=format!("{} · nicht verfolgt",index.kind(row.key));self.status();return}
        let mut dest=View{metric:self.view.metric,..View::default()};
        if n.is_dir(){dest.focus=row.key}
        else if self.view.mode!=Mode::Tree{
            dest.focus=n.parent;
            self.back.push(self.state());
            self.forward.clear();
            dest.selected.push(row.key);
            self.navigate(dest,false);
            return
        }else{
            message(self.window,&format!("{}\n\nGröße  {}\nBelegt  {}\nEindeutig  {}\nDatenströme  {}\nÄnderung (UTC)  {}",
                index.path(row.key).display(),bytes(n.logical,true),bytes(n.allocated,true),bytes(n.unique,true),bytes(n.ads,true),date(n.modified)));
            return
        }
        self.navigate(dest,true);
    }
    pub fn toggle(&mut self,id:u32){
        if self.index.as_ref().is_none_or(|i|i.node(id).first==NONE){return}
        let mut s=self.state();
        if !s.expanded.remove(&id){s.expanded.insert(id);}
        self.navigate(s,false);
    }
    pub fn act(&mut self,cmd:usize){
        match cmd{
            BROWSE=>{
                if let Some(p)=browse(self.window){self.begin(p,None);}
            }
            GO=>self.begin(PathBuf::from(value(self.ctl(PATH))),None),
            HOME=>{
                self.cancel_previous();
                self.home=true;self.index=None;self.error.clear();self.scanning=false;
                self.view=View::default();self.result=ResultSet::default();
                self.clear();self.set_count();self.layout();self.status();focus(self.ctl(PATH));
            }
            STOP if self.scanning=>{
                self.task.cancel();
                let c=self.task.clone();
                thread::spawn(move||c.interrupt_io());
                self.status();
            }
            PAUSE if self.scanning=>{
                self.paused=!self.paused;
                self.task.pause(self.paused);caption(self.ctl(PAUSE),if self.paused{"Fortsetzen"}else{"Pause"});self.status();
            }
            MENU=>{
                let items=[(HOME,"Laufwerke"),(BROWSE,"Ordner wählen …\tStrg+O"),(0,""),(EXACT,if self.exact{"IEC-Einheiten"}else{"Exakte Bytes"})];
                let id=popup(self.window,&items,anchor(self.ctl(MENU)));
                if id!=0{self.act(id);}
            }
            EXACT=>{self.exact=!self.exact;invalidate(self.list());self.status();}
            METRIC if !self.scanning=>{
                let choice=popup(self.window,&[(1,"Größe"),(2,"Belegt"),(3,"Eindeutig belegt")],anchor(self.ctl(METRIC)));
                if choice!=0{
                    let mut v=self.state();v.metric=match choice{1=>Metric::Logical,2=>Metric::Allocated,_=>Metric::Unique};
                    self.navigate(v,false);
                }
            }
            REFRESH if !self.home=>{
                let p=self.index.as_ref().map(|i|i.root.clone()).unwrap_or_else(||PathBuf::from(value(self.ctl(PATH))));
                self.begin(p,None);
            }
            BACK|FORWARD if !self.scanning=>{
                if let Some(target)=if cmd==BACK{self.back.pop()}else{self.forward.pop()}{
                    let state=self.state();
                    if cmd==BACK{self.forward.push(state)}else{self.back.push(state)}
                    self.navigate(target,false)
                }
            }
            TREE|LARGEST|UP if !self.home && !self.scanning=>{
                let Some(i)=self.index.as_ref()else{return};
                let focus=if cmd==UP{i.node(self.view.focus).parent}else{self.view.focus};
                let mode=if cmd==LARGEST{Mode::Largest}else{Mode::Tree};
                self.navigate(View{focus,mode,metric:self.view.metric,..View::default()},true);
            }
            STATUS if !self.error.is_empty()=>message(self.window,&self.error),
            _=>{}
        }
    }
    pub fn key(&mut self,msg:&MSG)->bool{
        let key=msg.wParam as u16;
        let ctrl=key_down(VK_CONTROL);
        let alt=key_down(VK_MENU);
        let w=msg.hwnd;
        let cmd=match key{
            VK_O if ctrl=>BROWSE,
            VK_L if ctrl=>{focus(self.ctl(PATH));send(self.ctl(PATH),EM_SETSEL,0,-1);return true}
            VK_LEFT if alt=>BACK,VK_RIGHT if alt=>FORWARD,VK_UP if alt=>UP,
            VK_F5=>REFRESH,
            VK_ESCAPE if self.scanning=>STOP,
            VK_RETURN if w==self.ctl(PATH)=>GO,
            VK_RETURN if w==self.list()=>{self.open(self.selection().first().copied());return true}
            VK_RETURN=>{send(w,BM_CLICK,0,0);return true}
            VK_TAB=>{
                // SAFETY: Walk tab stops only among the children of our window.
                let next=unsafe{GetNextDlgTabItem(self.window,w,key_down(VK_SHIFT) as i32)};
                if !next.is_null(){focus(next);}
                return true
            }
            VK_A if ctrl && w==self.list() && !self.home=>{
                self.select(usize::MAX,false);return true
            }
            VK_LEFT|VK_RIGHT if w==self.list() && self.view.mode==Mode::Tree=>{
                if let Some(&id)=self.selected_keys().first() && self.view.expanded.contains(&id)==(key==VK_LEFT){
                    self.toggle(id);
                }
                return true
            }
            _=>return false
        };
        post(self.window,WM_COMMAND,cmd,0);
        true
    }
}
