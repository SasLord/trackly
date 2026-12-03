//! Тихий запуск установщика (D-07, D-09). Аргументы подтверждены спайком (45-SPIKE.md).

use std::path::Path;

use super::UpdateError;
use crate::runtime::AppControl;

/// Аргументы NSIS: тихо, режим обновления, перезапуск после установки с `--minimized`
/// (совпадает с `autostart::MINIMIZED_ARG`). Источник: 45-SPIKE.md, подтверждены живьём.
pub const INSTALLER_ARGS: &[&str] = &["/S", "/UPDATE", "/R", "/ARGS", "--minimized"];

pub trait Installer: Send + Sync {
    /// Запустить установщик без ожидания завершения.
    fn launch(&self, installer: &Path) -> Result<(), UpdateError>;
}

/// Запустить установщик и при успехе выйти через `AppControl` (не в обход Tauri).
/// При ошибке запуска приложение продолжает работать.
pub async fn install_when_ready(
    installer: &dyn Installer,
    path: &Path,
    control: &dyn AppControl,
) -> Result<(), UpdateError> {
    installer.launch(path)?;
    control.exit(0);
    Ok(())
}

/// Windows: проверка файла непосредственно перед запуском (T-45-34), скрытый процесс.
/// Не компилировалась локально (macOS); проверит ci-full на windows-latest.
#[cfg(windows)]
pub struct WindowsInstaller {
    pub sha256: String,
    pub size: u64,
}

#[cfg(windows)]
impl Installer for WindowsInstaller {
    fn launch(&self, installer: &Path) -> Result<(), UpdateError> {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        const DETACHED_PROCESS: u32 = 0x0000_0008;
        super::verify::verify_file(installer, &self.sha256, self.size)?;
        std::process::Command::new(installer)
            .args(INSTALLER_ARGS)
            .creation_flags(CREATE_NO_WINDOW | DETACHED_PROCESS)
            .spawn()?;
        Ok(())
    }
}

/// Не-Windows: автообновления нет (D-09).
#[cfg(not(windows))]
pub struct UnsupportedInstaller;

#[cfg(not(windows))]
impl Installer for UnsupportedInstaller {
    fn launch(&self, _installer: &Path) -> Result<(), UpdateError> {
        Err(UpdateError::Unsupported)
    }
}
