use super::*;
use catalog::{Progress,Title};

fn unchanged(saved:&catalog::Saved, t:&Title, source:usize, current:Progress)->bool {
    let old=saved.progress;
    saved.source==source && saved.last.as_ref().is_some_and(|last|last.matches(t))
        && old.pos.abs_diff(current.pos)<10 && old.duration==current.duration
        && old.episode==current.episode && old.season==current.season
}

impl App {
    pub fn destination(&self,uri:&str)->bool {
        let current=self.playing.borrow();
        let Some(t)=current.as_ref() else { return false; };
        let site=self.service.get();
        let start=&t.urls[site];
        let page=uri.split(['?','#']).next().unwrap_or_default();
        let expected=start.split(['?','#']).next().unwrap_or_default();
        !expected.is_empty() && (page==expected || (site==1 && page.strip_prefix(expected)
            .is_some_and(|p| p.starts_with("/season-"))))
    }

    pub fn prepare_resume(&self,source:usize) {
        let saved=&self.home.borrow().lib.saved;
        if let Some(last)=&saved.last {
            if self.playing.borrow().as_ref().is_some_and(|t|t.has(&last.urls[source])) &&
                source==saved.source {
                progress::set_resume(saved.progress,last.info.series!=Some(false));
            }
        }
    }

    pub fn play(&self, mut t:Title, source:usize) {
        if !t.valid() { return; }
        self.home.borrow_mut().lib.update_playing(&mut t);
        let service=t.prefer(source);
        self.before_selection.set(Some(preferred()));
        self.playing.replace(Some(t));
        self.bar.set(None);
        self.open(service,0);
    }

    pub fn back_to_library(&self) {
        unsafe {
            KillTimer(self.window,RECORD);
            KillTimer(self.window,TIMEOUT);
            self.phase.set(Phase::Library);
            self.navigation.set(0);
            self.playing.take();
            self.before_selection.set(None);
            progress::clear();
            let _=self.view.SetIsMuted(true);
            let _=self.controller.SetIsVisible(false);
            let _=self.view.Stop();
            let _=self.view.Navigate(&HSTRING::from("about:blank"));
            ui::fullscreen(self,false);
            self.bar.set(None);
            ui::layout(self);
            windows_sys::Win32::UI::Input::KeyboardAndMouse::SetFocus(self.window);
        }
    }

    pub fn record(&self, navigation:u64, pos:u32, duration:u32, season:u32, episode:u32) {
        if self.phase.get()!=Phase::Ready || self.navigation.get()!=navigation { return; }
        let Some(t)=self.playing.borrow().clone() else { return };
        let mut screen=self.home.borrow_mut();
        let data=&mut screen.lib;
        let current=Progress{pos,duration,season,episode};
        if unchanged(&data.saved,&t,self.service.get(),current) { return; }
        data.saved.last=Some(t);
        data.saved.source=self.service.get();
        data.saved.progress=current;
        data.error = !data.saved.save();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn records_a_source_change_even_at_the_same_position() {
        let mut t = Title::new(catalog::Entry { url: "one".into(), ..Default::default() });
        t.urls[2] = "two".into();
        let progress = Progress { pos: 50, duration: 720, ..Default::default() };
        let saved = catalog::Saved { last: Some(t.clone()), progress, source: 0, ..Default::default() };
        assert!(unchanged(&saved, &t, 0, progress));
        assert!(!unchanged(&saved, &t, 2, progress));
    }
}
