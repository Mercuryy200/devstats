use clap::Parser;
use colored::*;
use std::collections::HashMap;
use std::path::Path;
use std::process::Command;
use walkdir::WalkDir;

#[derive(Parser)]
#[command(name = "devstats")]
#[command(about = "Analyze Git repository statistics", long_about = None)]
struct Cli {
    #[arg(default_value = ".")]
    path: String,
}
fn main() {
    let args = Cli::parse();
    
    if !Path::new(&args.path).exists() {
        eprintln!("{} Path does not exist: {}", 
                  "Error:".red().bold(), 
                  args.path);
        std::process::exit(1);
    }
    
    if !Path::new(&args.path).join(".git").exists() {
        eprintln!("{} Not a Git repository: {}", 
                  "Error:".red().bold(), 
                  args.path);
        eprintln!("{} Run 'git init' first or specify a valid Git repository", 
                  "Hint:".yellow().bold());
        std::process::exit(1);
    }

    println!("\n{} {}", 
             "Analyze".bold(), 
             "Repository Statistics".bold().cyan());
    println!("{}", "=".repeat(50).cyan());
    
    analyze_commits(&args.path);
    analyze_files(&args.path);
    
    println!("\n{}", "Analysis complete!".green().bold());
    println!();
}

fn analyze_commits(repo_path: &str) {
    println!("\n{}", "Git History:".bold());
    
    // Get total commits
    let commit_output = Command::new("git")
        .args(["log", "--oneline"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to execute git log");
    
    let commit_lines = String::from_utf8_lossy(&commit_output.stdout);
    let total_commits = commit_lines.lines().count();
    
    println!("  Total commits: {}", total_commits.to_string().green());
    
    // Get contributor statistics
    let author_output = Command::new("git")
        .args(["log", "--format=%an"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get authors");
    
    let authors = String::from_utf8_lossy(&author_output.stdout);
    let mut author_counts: HashMap<String, usize> = HashMap::new();
    
    for author in authors.lines() {
        *author_counts.entry(author.to_string()).or_insert(0) += 1;
    }
    
    // Sort contributors by commit count (descending)
    let mut sorted_authors: Vec<_> = author_counts.iter().collect();
    sorted_authors.sort_by(|a, b| b.1.cmp(a.1));
    
    // Show all contributors with percentages
    println!("\n  {}", "Contributors:".bold());
    for (author, count) in sorted_authors {
        let percentage = (*count * 100) / total_commits;
        println!("    {}: {} commits ({}%)", 
                 author.yellow(), 
                 count.to_string().green(),
                 percentage.to_string().cyan());
    }
    
    // Get first and last commit dates
    let first_commit = Command::new("git")
        .args(["log", "--reverse", "--format=%ai", "--max-count=1"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get first commit");
    
    let last_commit = Command::new("git")
        .args(["log", "--format=%ai", "--max-count=1"])
        .current_dir(repo_path)
        .output()
        .expect("Failed to get last commit");
    
    let first_date = String::from_utf8_lossy(&first_commit.stdout).trim().to_string();
    let last_date = String::from_utf8_lossy(&last_commit.stdout).trim().to_string();
    
    if !first_date.is_empty() {
        println!("\n  First commit: {}", first_date.split_whitespace().next().unwrap_or("Unknown").blue());
    }
    if !last_date.is_empty() {
        println!("  Latest commit: {}", last_date.split_whitespace().next().unwrap_or("Unknown").blue());
    }
}
fn analyze_files(repo_path: &str) {
    println!("\n{}", "Codebase Analysis:".bold());
    
    let mut extension_counts: HashMap<String, usize> = HashMap::new();
    let mut total_lines = 0;
    let mut total_files = 0;
    
    for entry in WalkDir::new(repo_path)
        .into_iter()
        .filter_map(|e| e.ok())
        .filter(|e| e.file_type().is_file())
    {
        let path = entry.path();
        
        // Skip hidden files and directories
        if path.to_string_lossy().contains("/.") || 
           path.to_string_lossy().contains("/node_modules/") ||
           path.to_string_lossy().contains("/target/") ||
           path.to_string_lossy().contains("/.git/") {
            continue;
        }
        
        // Count by extension
        if let Some(ext) = path.extension() {
            let ext_str = ext.to_string_lossy().to_lowercase();
            *extension_counts.entry(ext_str.clone()).or_insert(0) += 1;
            total_files += 1;

            
            // Count lines for code files
            if is_code_file(&ext_str) {
                if let Ok(contents) = std::fs::read_to_string(path) {
                    total_lines += contents.lines().count();
                }
            }
        }
    }
    
    println!("  Total files: {}", total_files.to_string().green());
    println!("  Total lines of code: {}", total_lines.to_string().green());
    
    // Show top file types
    let mut sorted_exts: Vec<_> = extension_counts.iter().collect();
    sorted_exts.sort_by(|a, b| b.1.cmp(a.1));
    
    println!("\n  {}", "Top file types:".bold());
    for (ext, count) in sorted_exts.iter().take(5) {
        let percentage = (**count as f64 / total_files as f64 * 100.0) as usize;
        println!("    .{}: {} files ({}%)", 
                 ext.cyan(), 
                 count.to_string().yellow(),
                 percentage.to_string().green());
    }
}

fn is_code_file(extension: &str) -> bool {
    matches!(
        extension,
        "rs" | "js" | "ts" | "jsx" | "tsx" | "py" | "java" | 
        "c" | "cpp" | "h" | "cs" | "swift" | "kt" | "php" | 
        "go" | "rb" | "vue" | "html" | "css" | "scss"
    )
}