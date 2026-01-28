/*!
Defines the data model for gcov reports, version 2.
All line numbers start at 1.
*/

use serde::Deserialize;
use std::hash::{Hash, Hasher};

#[derive(Deserialize, Debug, Clone)]
pub struct GcovReport {
    /// Working directory where a compilation unit was compiled
    pub current_working_directory: String,
    /// Name of the data file (GCDA)
    pub data_file: String,
    /// Semantic version of the format
    pub format_version: String,
    /// Version of the GCC compiler
    pub gcc_version: String,
    /// List of files with coverage information
    pub files: Vec<GcovFile>,
}

impl Hash for GcovReport {
    fn hash<H: Hasher>(&self, state: &mut H) {
        for file in &self.files {
            file.file.hash(state);
            for line in &file.lines {
                line.line_number.hash(state);
                (line.count > 0).hash(state);
            }
        }
    }
}

impl PartialEq<Self> for GcovReport {
    fn eq(&self, other: &Self) -> bool {
        if self.files.len() < other.files.len() {
            return other.eq(self);
        }
        for (file1, file2) in self.files.iter().zip(other.files.iter()) {
            if file1 != file2 {
                return false;
            }
        }
        for i in other.files.len()..self.files.len() {
            if self.files[i].lines.iter().any(|l| l.covered()) {
                return false;
            }
        }
        true
    }
}

impl Eq for GcovReport {}

impl GcovReport {
    pub fn merge_with(mut self, other: GcovReport) -> GcovReport {
        // could be more clever here
        self.files.extend(other.files);
        self
    }
    pub fn total_covered_lines(&self) -> usize {
        self.files.iter().map(|f| f.total_covered_lines()).sum()
    }

    pub fn total_lines(&self) -> usize {
        self.files.iter().map(|f| f.lines.len()).sum()
    }

    pub fn coverage_percent(&self) -> f64 {
        let covered = self.total_covered_lines();
        let total = self.total_lines();
        if total == 0 {
            return 0.0;
        }
        covered as f64 / total as f64 * 100.0
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct GcovFile {
    /// Name of the source file
    pub file: String,
    /// List of functions in the file
    pub functions: Vec<GcovFunction>,
    /// List of lines in the file
    pub lines: Vec<GcovLine>,
}

impl GcovFile {
    pub fn total_covered_lines(&self) -> usize {
        self.lines.iter().filter(|l| l.covered()).count()
    }
}

impl PartialEq for GcovFile {
    fn eq(&self, other: &Self) -> bool {
        if self.file != other.file {
            return false;
        }
        if self.lines.len() != other.lines.len() {
            return false;
        }
        for (line_self, line_other) in self.lines.iter().zip(other.lines.iter()) {
            if line_self.line_number != line_other.line_number {
                return false;
            }
            if line_self.covered() != line_other.covered() {
                return false;
            }
        }
        true
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct GcovFunction {
    /// Number of blocks that are in the function
    pub blocks: usize,
    /// Number of executed blocks of the function
    pub blocks_executed: usize,
    /// Demangled name of the function
    pub demangled_name: String,
    /// Column in the source file where the function ends
    pub end_column: usize,
    /// Line in the source file where the function ends
    pub end_line: usize,
    /// Number of executions of the function
    pub execution_count: usize,
    /// Name of the function
    pub name: String,
    /// Column in the source file where the function begins
    pub start_column: usize,
    /// Line in the source file where the function begins
    pub start_line: usize,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GcovLine {
    /// IDs of basic blocks that belong to the line
    pub block_ids: Option<Vec<usize>>,
    pub branches: Vec<GcovBranch>,
    pub calls: Option<Vec<GcovCall>>,
    /// Number of executions of the line
    pub count: usize,
    /// Line number in the source file, starting at 1
    pub line_number: usize,
    /// Flag whether the line contains an unexpected block (not all statements on the line are executed)
    pub unexecuted_block: bool,
    /// A name of a function this line belongs to (for a line with inlined statements can be not set)
    pub function_name: String,
}

impl GcovLine {
    pub fn covered(&self) -> bool {
        self.count > 0
    }
}

#[derive(Deserialize, Debug, Clone)]
pub struct GcovBranch {
    /// Number of executions of the branch
    pub count: usize,
    /// ID of the basic block where this branch happens
    pub destination_block_id: Option<usize>,
    /// True when the branch is a fall through branch
    pub fallthrough: bool,
    /// ID of the basic block where this branch happens
    pub source_block_id: Option<usize>,
    /// True when the branch is an exceptional branch
    pub throw: bool,
}

#[derive(Deserialize, Debug, Clone)]
pub struct GcovCall {
    /// ID of the basic block this calls continues after returns
    pub destination_block_id: usize,
    /// Number of times a function call returned
    pub returned: usize,
    /// ID of the basic block where this call happens
    pub source_block_id: usize,
}

#[cfg(test)]
mod tests {
    use crate::gcov::model::{GcovBranch, GcovCall, GcovFile, GcovFunction, GcovLine, GcovReport};
    use crate::gcov::read_gcov_json_gz_file;
    use color_eyre::Result;
    use quickcheck::{quickcheck, Arbitrary, Gen};

    const DATA_FILE: &str = "tests/resources/gcov-output/1.gcov.json.gz";

    quickcheck! {
        fn test_coverage_eq_reflexivity(coverage: GcovReport) -> bool {
            coverage.eq(&coverage)
        }
        fn test_coverage_eq_transitivity(coverage_a: GcovReport, coverage_b: GcovReport, coverage_c: GcovReport) -> bool {
            !coverage_a.eq(&coverage_b) || !coverage_b.eq(&coverage_c) || coverage_a.eq(&coverage_c)
        }
        fn test_coverage_eq_symmetry(coverage_a: GcovReport, coverage_b: GcovReport) -> bool {
            coverage_a.eq(&coverage_b) == coverage_b.eq(&coverage_a)
        }
    }

    #[test]
    fn test_eq() -> Result<()> {
        let report1 = read_gcov_json_gz_file(DATA_FILE)?;
        let report2 = read_gcov_json_gz_file(DATA_FILE)?;
        assert_eq!(report1, report2);
        assert_eq!(report2, report1);
        Ok(())
    }
    #[test]
    fn test_eq_empty() -> Result<()> {
        let mut report1 = read_gcov_json_gz_file(DATA_FILE)?;
        let mut report2 = read_gcov_json_gz_file(DATA_FILE)?;
        assert_eq!(report1.files.len(), 2);
        assert_eq!(report2.files.len(), 2);
        assert_eq!(report1.files[0].file, report2.files[0].file);
        for line in report1.files[0].lines.iter_mut() {
            line.count = 0;
        }
        for line in report1.files[1].lines.iter_mut() {
            line.count = 0;
        }
        report2.files.clear();

        assert_eq!(report1, report2);
        assert_eq!(report2, report1);
        Ok(())
    }
    #[test]
    fn test_coverage_computation() -> Result<()> {
        let report1 = read_gcov_json_gz_file(DATA_FILE)?;
        let mut report2 = read_gcov_json_gz_file(DATA_FILE)?;
        assert_eq!(report1.files.len(), 2);
        assert_eq!(report2.files.len(), 2);
        assert_eq!(report1.files[0].file, report2.files[0].file);
        report2.files.clear();

        assert_eq!(report1.total_covered_lines(), 166);
        assert_eq!(report2.total_covered_lines(), 0);

        assert_eq!(report1.total_lines(), 522);
        assert_eq!(report2.total_lines(), 0);

        assert!(report1.coverage_percent() - 31.8 < 0.1);
        assert_eq!(report2.coverage_percent(), 0.0);
        Ok(())
    }

    impl Arbitrary for GcovReport {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovReport {
                gcc_version: String::arbitrary(g),
                data_file: String::arbitrary(g),
                current_working_directory: String::arbitrary(g),
                format_version: String::arbitrary(g),
                files: Vec::arbitrary(g),
            }
        }
    }

    impl Arbitrary for GcovFile {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovFile {
                file: String::arbitrary(g),
                functions: Vec::arbitrary(g),
                lines: Vec::arbitrary(g),
            }
        }
    }

    impl Arbitrary for GcovFunction {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovFunction {
                name: String::arbitrary(g),
                demangled_name: String::arbitrary(g),
                blocks: usize::arbitrary(g),
                blocks_executed: usize::arbitrary(g),
                end_column: usize::arbitrary(g),
                end_line: usize::arbitrary(g),
                execution_count: usize::arbitrary(g),
                start_column: usize::arbitrary(g),
                start_line: usize::arbitrary(g),
            }
        }
    }

    impl Arbitrary for GcovLine {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovLine {
                block_ids: Option::arbitrary(g),
                branches: Vec::arbitrary(g),
                calls: Option::arbitrary(g),
                count: usize::arbitrary(g),
                line_number: usize::arbitrary(g),
                unexecuted_block: bool::arbitrary(g),
                function_name: String::arbitrary(g),
            }
        }
    }

    impl Arbitrary for GcovCall {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovCall {
                destination_block_id: usize::arbitrary(g),
                returned: usize::arbitrary(g),
                source_block_id: usize::arbitrary(g),
            }
        }
    }

    impl Arbitrary for GcovBranch {
        fn arbitrary(g: &mut Gen) -> Self {
            GcovBranch {
                count: usize::arbitrary(g),
                destination_block_id: Option::arbitrary(g),
                fallthrough: bool::arbitrary(g),
                source_block_id: Option::arbitrary(g),
                throw: bool::arbitrary(g),
            }
        }
    }
}
