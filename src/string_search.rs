use core::fmt;

use SearchType::*;


/// The type of the search to do with the passed in string
pub enum SearchType{
    /// Simple string pattern search using .find on the string
    StrSearch
}

pub struct SearchResult{
    source: String,
    line_number: usize
}

impl SearchResult{
    pub fn new(source: String, line_number: usize) -> SearchResult {
        SearchResult { source, line_number }
    }
}

impl fmt::Display for SearchResult {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {}", self.line_number, self.source)
    }
}

/// Internal struct to pass the raw (uncolored) search result back to the caller
struct RawSearchResult<'a> {
    pub source: &'a str,
    pub start_index: usize,
    pub end_index: usize,
    pub line_number: usize
}

impl<'a> RawSearchResult<'a> {
    pub fn new(source: &'a str, start_index: usize, end_index: usize, line_number: usize) -> RawSearchResult<'a> {
        RawSearchResult { source, start_index, end_index, line_number }
    }
}

pub fn find<'a>(source: &'a str, keyword: &str, search_type: SearchType) -> Option<Vec<SearchResult>> {
    const RED: &str = "\x1b[31m";
    const RESET: &str = "\x1b[0m";
    
    match  search_type {
        StrSearch => {
            let results = str_search(&source, &keyword)?;
            let mut colored_results: Vec<SearchResult> = vec![];

            for result in results {
                let mut colored: String = result.source.to_string();
                colored.insert_str(result.start_index, RED);
                colored.insert_str(result.end_index + 5, RESET);
                colored_results.push(SearchResult::new(std::mem::take(&mut colored), result.line_number));
            }
            return Some(colored_results)            
        }
    };
}

// (line as str, first index, last index)
fn str_search<'a>(source: &'a str, keyword: &str) -> Option<Vec<RawSearchResult<'a>>> {
    let mut results: Vec<RawSearchResult<'a>> = vec![];

    for (line_num, line) in source.lines().enumerate() {
        // println!("\t\tSearching line: {}", line);
        match line.find(keyword) {
            Some(i) => results.push(RawSearchResult::new(&line, i, i + keyword.len(), line_num)),
            None => continue
        }
    };

    if ! results.is_empty() {
        return Some(results)
    } 
    None
}