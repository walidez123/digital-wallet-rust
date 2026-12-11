use laravel::config::filesystems::{Filesystems, LocalDisk};
use laravel::config::{self, Env};

#[config::section]
fn filesystems(env: &Env) -> Filesystems {
    let mut filesystems = Filesystems::from_env(env);

    filesystems.add_disk("receipts", LocalDisk::new("storage/app/private/receipts"));
    filesystems.add_disk("attachments", LocalDisk::new("storage/app/private/attachments"));

    filesystems
}
