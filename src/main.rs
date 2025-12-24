use tokio::{
    self, fs, io, sync::Semaphore
};

use futures::StreamExt;
use futures::stream::FuturesUnordered;

use std::process::exit;
use std::sync::Arc;
use std::path::PathBuf;

mod string_search;

fn print_help(){
    println!("rgrep [PATH] [SEARCH EXPRESSION] [OTHER FLAGS]\n");
    println!("[PATH]: The path to search from");
    println!("[SEARCH EXPRESSION]: The expression to search (caps matter)");
    println!("[OTHER FLAGS]: Currently there is no other flag :)");
    exit(0);
}

#[tokio::main(flavor = "multi_thread", worker_threads = 12)]
async fn main() {
    let args: Vec<String> = std::env::args().into_iter().collect();

    if args.len() == 2 && args[1] == "-h" {
        print_help();
    }

    if args.len() < 3 {
        eprintln!("Not enough arguments were supplied");
        eprintln!("Use -h to see help");
        exit(1);
    }
    // =======

    let scan_root = PathBuf::from(&args[1]);
    let search_expression = Arc::new(args[2].clone());

    let file_open_sem = Arc::new(Semaphore::new(69));
    // let mut search_tasks = FuturesUnordered::new();
    let f = move |path: PathBuf| {
        let expression = Arc::clone(&search_expression);
        let sem = Arc::clone(&file_open_sem);
        tokio::spawn(async move {
            search_in_file(path, expression, sem).await;
        })
    };

    // Concurent directories open at once
    let dir_open_sem = Arc::new(Semaphore::new(69));
    let handles = match open_recursively(scan_root.clone(), Arc::clone(&dir_open_sem), &f).await {
        Ok(handles) => handles, 
        Err(e) => panic!("Failed to open {}: {}", scan_root.display(), e.to_string())
    };

    let mut futures = FuturesUnordered::new();
    for handle in handles {
        futures.push(handle);
    }

    while futures.next().await.is_some() {}
}

async fn search_in_file(path: PathBuf, expression: Arc<String>, max_files_open_semaphore: Arc<Semaphore>){
    // println!("Searching {} file {}", expression, path.display());
    let file = {
        // Acquire/await permit
        let _sem = max_files_open_semaphore.acquire().await.expect("Failed to acquire max_files_open_semaphore for opening files");
        // Open file
        match fs::read_to_string(&path).await {
            Ok(file) => file,
            Err(e) => {
                eprintln!("Failed to open {}: {}", path.display(), e.to_string());
                drop(_sem);
                return
            }
        }
    };
    // Pass file to search funciton (blocking)
    if let Some(results) = string_search::find(&file, &expression, string_search::SearchType::StrSearch) {
        println!("{}:", path.display());
        for line in results {
            println!("\t{}", line);
        }
        println!("");
    }
}


/// Opens a folder, and every other folder in it.
/// Executes f on every file, passing in the path as PathBuf
/// For files it failed to open it prints to stderr
async fn open_recursively<T, R>(path: PathBuf, sem: Arc<Semaphore>, f: &T) -> Result<Vec<R>, io::Error> 
    where
        T: Fn(PathBuf) -> R + Send + 'static
{
    // Lazily request the entries in a dir
    let mut entries = {
        let _permit = sem.acquire().await.unwrap();
        match fs::read_dir(&path).await {
            Ok(entries) => entries,
            Err(e) => {
                eprintln!("Failed to open directory in {}: {}", path.display(), e.to_string());
                return Err(e);
            }
        }
    };

    let mut tasks = FuturesUnordered::new();
    let mut f_returns: Vec<R> = vec![];

    while let Ok(Some(entry)) = entries.next_entry().await {
        match entry.metadata().await {
            Ok(meta) => {
                if meta.is_symlink() {
                    continue;
                } else if meta.is_dir() {
                    let sem_s = Arc::clone(&sem);
                    tasks.push(open_recursively(entry.path(), sem_s, f));
                } else {
                    f_returns.push(f(entry.path()));
                    // println!("Opened a file {}", entry.path().display());
                }
            },
            Err(e) => eprintln!("Failed to get the type of a file in {}: {}", &path.display(), e.to_string())
        }
    };

    while let Some(res) = tasks.next().await {
        if let Ok(mut res) = res {
            f_returns.append(&mut res);
        }
    }
    
    Ok(f_returns)
}