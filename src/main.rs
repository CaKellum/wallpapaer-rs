/* objectives that need to happen:
 * --- nice to add features ---
 * supported file type validation
 * read env vars to get download and config path
 * update it so that each curl command will be pushed on to it's own thread
 */

use curl::easy::Easy;
use std::{
    fmt,
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    thread, usize, vec,
};
use url::Url;

#[inline(always)]
fn err_out(args: fmt::Arguments<'_>) {
    let _ = io::stderr().write_fmt(args);
}

#[inline(always)]
fn remove_were<T>(vector: &mut Vec<T>, mut predicate: impl FnMut(&T) -> bool) {
    vector.retain(|item| !predicate(item));
}

struct RemoteImage {
    name: String,
    link: String,
}

impl RemoteImage {
    const MAX_DOWNLOAD_SIZE: usize = 128 * 1024 * 1024;

    fn validate_link(&self) -> bool {
        Url::parse(&self.link).is_ok()
    }

    fn get_image(self, download_path: &str) {
        let mut image_buff: Vec<u8> = Vec::new();

        let mut download_request = Easy::new();
        match download_request.url(&self.link) {
            Ok(_) => {}
            Err(_) => {
                err_out(format_args!("err processing {}", self.link));
                return;
            }
        }
        let _ = download_request.fail_on_error(true);

        let mut too_large = false;
        {
            let mut transfer = download_request.transfer();
            let _ = transfer.write_function(|data| {
                if image_buff.len().saturating_add(data.len()) > Self::MAX_DOWNLOAD_SIZE {
                    too_large = true;
                    return Ok(0);
                }
                image_buff.extend_from_slice(data);
                return Ok(data.len());
            });
            match transfer.perform() {
                Ok(_) => {}
                Err(_) => {
                    return;
                }
            };
        }
        if image_buff.is_empty() || too_large {
            image_buff.clear();
            return;
        }
        let path = download_path.to_owned().to_string() + "/" + &self.name;
        let image_file = OpenOptions::new().write(true).create_new(true).open(&path);
        if let Ok(mut image_file) = image_file {
            match image_file.write_all(&image_buff) {
                Ok(_) => {}
                Err(_) => {
                    let _ = fs::remove_file(&path);
                    err_out(format_args!("error writing to {path}"));
                }
            };
        } else {
            err_out(format_args!("error creating file at {path}"));
        }
    }
}

fn get_config_file(config_path: &str) -> File {
    match File::open(config_path) {
        Ok(file) => file,
        Err(_) => OpenOptions::new()
            .read(true)
            .write(true)
            .create_new(true)
            .open(config_path)
            .expect("Failed to create file at {path}"),
    }
}

fn get_download_folder(download_path: &str) -> fs::ReadDir {
    match fs::read_dir(download_path) {
        Ok(dir_iter) => dir_iter,
        Err(err) => {
            match err.kind() {
                std::io::ErrorKind::NotFound => {
                    fs::create_dir(&download_path)
                        .expect("failed to create the wallpapers directory");
                    fs::read_dir(&download_path)
                        .expect("failed to read newly created wallpapers directory")
                }
                // this shouldn't happen unless the user is fucckng around
                std::io::ErrorKind::NotADirectory => panic!(" path is not a directory"),
                _ => panic!("unexpected error accessing downloads path"),
            }
        }
    }
}

fn get_config_path() -> String {
    match std::env::var("WALLPAPER_CONFIG") {
        Ok(path) => path,
        Err(_) => {
            let default_dir_name = ".config/wallpaper.conf";
            let home =
                std::env::var("HOME").expect("you need to set the 'WALLPAPER_CONFIG' env var");
            home + "/" + default_dir_name
        }
    }
}
fn get_download_path() -> String {
    match std::env::var("WALLPAPER_PATH") {
        Ok(path) => path,
        Err(_) => {
            let default_dir_name = ".wallpapers";
            let home = std::env::var("HOME").expect("you need to set the 'WALLPAPER_PATH' env var");
            home + "/" + default_dir_name
        }
    }
}

fn process_config_file() -> Option<Vec<RemoteImage>> {
    let config_path = get_config_path();
    let mut config_file = get_config_file(&config_path);
    let mut buff = String::new();
    let len = config_file.read_to_string(&mut buff);
    if len.is_err() {
        return None;
    }
    let mut named_files = vec![];
    buff.trim().split("\n").for_each(|x| {
        if let Some(loc) = x.find("|") {
            let (name, link) = x.split_at(loc);
            let pot_remote_img = RemoteImage {
                name: name.trim().to_string(),
                link: link.replace("|", "").trim().to_string(),
            };
            if pot_remote_img.validate_link() {
                named_files.push(pot_remote_img);
            } else {
                err_out(format_args!("{} is an invalid URL", &pot_remote_img.link));
            }
        } else {
            if x.is_empty() {
                err_out(format_args!("empty line detected"));
            } else {
                err_out(format_args!(
                    "err: malformed line in the configuration: {x}"
                ));
            }
        }
    });
    return Some(named_files);
}

fn main() {
    let download_path = get_download_path();
    let download_directory = get_download_folder(&download_path);
    let mut named_files = process_config_file().expect("should at least be an empty list");
    for file in download_directory.flatten() {
        let path = file.path();
        if path.is_dir() {
            continue;
        }
        remove_were(&mut named_files, |ri| {
            if let Some(file_name) = path.iter().last()
                && let Some(str_name) = file_name.to_str()
                && str_name == ri.name.as_str()
            {
                println!("skipping {} because it is already existing", ri.name);
                return true;
            }
            return false;
        });
    }

    thread::scope(|s| {
        for item in named_files {
            s.spawn(|| {
                item.get_image(&download_path);
            });
        }
    });
}
