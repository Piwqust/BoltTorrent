//! `UpdatesApi` over the services.

use super::*;

impl UpdatesApi for LiveCalls {
    fn view(&self) -> UpdateView {
        self.services.update_view()
    }

    fn check(&self) -> Call<()> {
        self.services.check_update();
        ready(Ok(()))
    }

    fn download(&self) -> Call<()> {
        self.services.download_update();
        ready(Ok(()))
    }

    fn cancel(&self) -> Call<()> {
        self.services.cancel_update();
        ready(Ok(()))
    }

    fn install(&self, minimized: bool) -> Call<()> {
        self.call(async move |s| {
            use service::update::Relaunch;
            s.install_update(if minimized { Relaunch::Hidden } else { Relaunch::Shown })
                .await
                .map_err(|f| anyhow::anyhow!(crate::views::settings::updates::fault_words(&f)))
        })
    }

    fn picture(&self, p: &Picture) -> Call<PathBuf> {
        let p = p.clone();
        self.call(async move |s| {
            s.update_picture(&p).await.map_err(|f| anyhow::anyhow!("{}: {f:?}", p.file))
        })
    }

    fn move_to_applications(&self) -> Call<()> {
        self.call(async move |s| {
            s.move_to_applications()
                .await
                .map_err(|f| anyhow::anyhow!(crate::views::settings::updates::fault_words(&f)))
        })
    }
}
