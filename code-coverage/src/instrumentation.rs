use std::collections::HashSet;
use std::fs::File;
use std::io::Write;
use std::path::{Path, PathBuf};

use color_eyre::eyre::{eyre, ContextCompat};
use color_eyre::Result;
use log::info;
use streaming_iterator::StreamingIterator;
use tree_sitter::{Language, Query, QueryCursor, Tree, TreeCursor};

const ENTRYPOINT_QUERY: &str = r#"(function_definition
  declarator: (function_declarator
                declarator: (identifier) @ident (#eq? @ident "main")))"#;

const INSTRUMENTATION_FUNCTION_NAME: &str = "output_instrumentation";
const INSTRUMENTATION_FAILURE_EXIT_CODE: i32 = -42;

pub struct ProcessedFile {
    pub lines_total: usize,
    pub lines_instrumented: HashSet<usize>,
    pub relative_path: PathBuf,
}
pub fn does_code_contain_main(language: &Language, tree: &Tree, code: &str) -> Result<bool> {
    let query = Query::new(language, ENTRYPOINT_QUERY)?;
    let mut query_cursor = QueryCursor::new();
    let mut captures = query_cursor.captures(&query, tree.root_node(), code.as_bytes());
    Ok(captures.next().is_some())
}

pub struct Instrumentor<'code> {
    cursor: TreeCursor<'code>,
    source_code: &'code str,
    lines: usize,
    source_filename: String,
    last_instrumented_line: Option<usize>,
    lines_instrumented: HashSet<usize>,
    buffer: String,
    other_files: Option<Vec<ProcessedFile>>,
    multifile: bool,
    output_folder: Option<PathBuf>,
}

impl<'a> Instrumentor<'a> {
    pub fn new(
        cursor: TreeCursor<'a>,
        source_code: &'a str,
        source_filename: String,
        other_files: Option<Vec<ProcessedFile>>,
        multifile: bool,
        output_folder: Option<PathBuf>,
    ) -> Self {
        Instrumentor {
            cursor,
            source_code,
            lines: 0,
            source_filename,
            last_instrumented_line: None,
            buffer: String::new(),
            other_files,
            lines_instrumented: HashSet::new(),
            multifile,
            output_folder,
        }
    }
    pub fn get_lines_instrumented(self) -> HashSet<usize> {
        self.lines_instrumented
    }

    fn function_definition(&mut self) -> Result<()> {
        let node = self.cursor.node();
        assert_eq!(node.kind(), "function_definition");
        let function_identifier = node
            .child_by_field_name("declarator")
            .and_then(|c| c.child_by_field_name("declarator"))
            .context("Function does not have a name")?;
        let function_name = function_identifier.utf8_text(self.source_code.as_bytes())?;
        let mut last_line = self.cursor.node().start_position().row;
        assert!(self.cursor.goto_first_child());
        while self.cursor.field_name() != Some("body") {
            if self.cursor.node().start_position().row > last_line {
                self.buffer.push('\n');
                last_line = self.cursor.node().start_position().row;
            }
            self.buffer
                .push_str(self.cursor.node().utf8_text(self.source_code.as_bytes())?);
            self.buffer.push(' ');

            if !self.cursor.goto_next_sibling() {
                return Err(eyre!("function_definition does not have a body"));
            }
        }
        self.buffer.push('\n');
        self.function_body(function_name)?;

        self.cursor.goto_parent();
        Ok(())
    }
    fn visit(&mut self) -> Result<()> {
        let node = self.cursor.node();
        if !node.is_named() || node.kind().ends_with("literal") {
            self.buffer
                .push_str(node.utf8_text(self.source_code.as_bytes())?);
            self.buffer.push(' ');
            return Ok(());
        }

        if self
            .last_instrumented_line
            .is_none_or(|line| line < node.start_position().row)
        {
            self.instrument_single_line(node.start_position().row)?;
            self.last_instrumented_line = Some(node.start_position().row);
        }

        if matches!(node.kind(), "for_statement" | "while_statement") {
            self.visit_block_statement()?;
            return Ok(());
        }
        if node.kind() == "if_statement" {
            self.visit_if_statement()?;
            return Ok(());
        }

        self.buffer
            .push_str(node.utf8_text(self.source_code.as_bytes())?);
        self.buffer.push('\n');
        Ok(())
    }

    fn visit_if_statement(&mut self) -> Result<()> {
        self.cursor.goto_first_child();
        while self.cursor.field_name() != Some("consequence") {
            self.buffer
                .push_str(self.cursor.node().utf8_text(self.source_code.as_bytes())?);
            self.buffer.push(' ');
            if !self.cursor.goto_next_sibling() {
                return Err(eyre!("if statement does not have a consequence"))?;
            }
        }
        self.cursor.goto_first_child();
        loop {
            self.visit()?;
            if !self.cursor.goto_next_sibling() {
                break;
            }
        }
        self.cursor.goto_parent();
        if !self.cursor.goto_next_sibling() {
            self.cursor.goto_parent();
            return Ok(());
        }
        while self.cursor.field_name() != Some("alternative") {
            self.buffer
                .push_str(self.cursor.node().utf8_text(self.source_code.as_bytes())?);
            self.buffer.push(' ');
            if !self.cursor.goto_next_sibling() {
                // if statement does not have an alternative
                self.cursor.goto_parent();
                return Ok(());
            }
        }
        self.cursor.goto_first_child();
        self.buffer
            .push_str(self.cursor.node().utf8_text(self.source_code.as_bytes())?);
        self.buffer.push(' ');
        self.buffer.push('{');
        self.cursor.goto_next_sibling();
        if self.cursor.node().kind() == "if_statement" {
            let node = self.cursor.node();
            if self
                .last_instrumented_line
                .is_none_or(|line| line < node.start_position().row)
            {
                self.instrument_single_line(node.start_position().row)?;
                self.last_instrumented_line = Some(node.start_position().row);
            }
            self.visit_if_statement()?;
        } else {
            self.cursor.goto_first_child();
            loop {
                self.visit()?;
                if !self.cursor.goto_next_sibling() {
                    break;
                }
            }
            self.cursor.goto_parent();
        }
        self.buffer.push('}');
        self.cursor.goto_parent();

        self.cursor.goto_parent();
        Ok(())
    }

    fn visit_block_statement(&mut self) -> Result<()> {
        self.cursor.goto_first_child();
        while self.cursor.field_name() != Some("body") {
            self.buffer
                .push_str(self.cursor.node().utf8_text(self.source_code.as_bytes())?);
            self.buffer.push('\n');
            if !self.cursor.goto_next_sibling() {
                return Err(eyre!("statement does not have a body"))?;
            }
        }
        self.cursor.goto_first_child();
        self.buffer.push_str("{ \n");
        loop {
            self.visit()?;
            if !self.cursor.goto_next_sibling() {
                break;
            }
        }
        self.cursor.goto_parent();
        self.buffer.push_str("} \n");

        self.cursor.goto_parent();
        Ok(())
    }

    fn function_body(&mut self, function_name: &str) -> Result<()> {
        assert_eq!(self.cursor.node().kind(), "compound_statement");
        assert!(self.cursor.goto_first_child());
        assert_eq!(self.cursor.node().kind(), "{");
        self.buffer.push('{');
        self.buffer.push('\n');
        assert!(self.cursor.goto_next_sibling());
        if function_name == "main" {
            self.main_function()?;
        }
        loop {
            self.visit()?;
            if !self.cursor.goto_next_sibling() {
                break;
            }
        }
        self.cursor.goto_parent();
        Ok(())
    }
    /// Write instrumentation code that is specific to the beginning of the main function.
    fn main_function(&mut self) -> Result<()> {
        // if atexit fails to register our instrumentation function, return early with failure
        self.buffer.push_str(&format!("if(atexit({INSTRUMENTATION_FUNCTION_NAME})) {{ return {INSTRUMENTATION_FAILURE_EXIT_CODE}; }}\n"));
        Ok(())
    }
    fn filename_to_identifier(&self) -> String {
        Self::string_to_identifier(&self.source_filename)
    }
    fn string_to_identifier(s: &str) -> String {
        s.chars()
            .map(|c| if c.is_alphanumeric() { c } else { '_' })
            .collect::<String>()
    }
    pub fn run(&mut self) -> Result<()> {
        let node = self.cursor.node();
        info!("{}", node.to_sexp());
        assert_eq!(node.kind(), "translation_unit");
        self.lines = node.end_position().row;
        self.cursor.goto_first_child();
        loop {
            let node = self.cursor.node();
            if node.kind() == "function_definition" {
                self.function_definition()?;
            } else {
                self.buffer
                    .push_str(node.utf8_text(self.source_code.as_bytes())?);
                self.buffer.push('\n');
            }
            if !self.cursor.goto_next_sibling() {
                break;
            }
        }
        self.instrument_header()?;
        Ok(())
    }
    fn instrument_declaration(&self) -> String {
        let lines = self.lines;
        let filename = self.filename_to_identifier();
        format!("int instrumentation_{filename}[{lines}];\n")
    }
    fn single_lcov(
        buffer: &mut String,
        test_name: &str,
        filename: &str,
        lines: usize,
        identifier: &str,
        instrumented: &HashSet<usize>,
    ) {
        let instrumented_count = instrumented.len();
        buffer.push_str(&format!(
            r#"
    fprintf(fptr, "SF:{filename}\n");
    covered = 0;
    for(int i = 0; i < {lines}; i++) {{
        if(instrumentation_{identifier}[i] == 0) continue;
        covered++;
    }}
    "#
        ));
        for line in instrumented {
            let one_based_line = line + 1;
            buffer.push_str(&format!(r#"fprintf(fptr, "DA:%d,%d\n", {one_based_line}, instrumentation_{identifier}[{line}]);"#));
        }
        buffer.push_str(&format!(
            r#"
    fprintf(fptr, "LH:%d\n", covered);
    fprintf(fptr, "LF:{instrumented_count}\n");
    fprintf(fptr, "end_of_record\n");
    "#
        ));
    }
    fn instrument_header(&mut self) -> Result<()> {
        if self.other_files.is_none() {
            if self.multifile {
                // should be relative path, but let's disregard multiple folders for now
                self.buffer.insert_str(0, "#include \"./aptinstrum.h\"\n");
            }
            return Ok(());
        }
        let other_files = self.other_files.as_ref().unwrap();
        let mut local_buffer = String::new();
        let mut aptinstrum_buffer = String::new();
        aptinstrum_buffer.push_str("#ifndef APTINSTRUM_H\n");
        aptinstrum_buffer.push_str("#define APTINSTRUM_H\n");
        local_buffer.push_str("#include <stdio.h>\n");
        local_buffer.push_str("#include <stdlib.h>\n");
        local_buffer.push_str(&self.instrument_declaration());
        for other_file in other_files {
            let identifier = Self::string_to_identifier(
                other_file.relative_path.to_str().context("Bad filename")?,
            );
            let lines = other_file.lines_total;
            local_buffer.push_str(&format!("int instrumentation_{identifier}[{lines}];\n"));
            aptinstrum_buffer.push_str(&format!(
                "extern int instrumentation_{identifier}[{lines}];\n"
            ));
        }
        aptinstrum_buffer.push_str("#endif\n");
        let identifier = self.filename_to_identifier();
        let filename = &self.source_filename;
        let lines = self.lines;
        let instrumented = &self.lines_instrumented;
        local_buffer.push_str(&format!(
            r#"
void {INSTRUMENTATION_FUNCTION_NAME}(void) {{
    FILE *fptr = fopen("coverage.lcov", "w");
    int covered;
    fprintf(fptr, "TN:main\n");
    "#
        ));
        Self::single_lcov(
            &mut local_buffer,
            &identifier,
            filename,
            lines,
            &identifier,
            instrumented,
        );
        for other in other_files {
            let filename = other.relative_path.to_str().context("Bad path")?;
            let identifier = Self::string_to_identifier(filename);
            let lines = other.lines_total;
            let instrumented = &other.lines_instrumented;
            Self::single_lcov(
                &mut local_buffer,
                &identifier,
                filename,
                lines,
                &identifier,
                instrumented,
            );
        }
        local_buffer.push_str("fclose(fptr);\n}\n");
        local_buffer.push('\n');
        File::create(
            self.output_folder
                .as_ref()
                .context("Path not specified")?
                .join("aptinstrum.h"),
        )?
        .write_all(aptinstrum_buffer.as_bytes())?;
        self.buffer.insert_str(0, &local_buffer);
        // should be relative path, but let's disregard multiple folders for now
        self.buffer.insert_str(0, "#include \"./aptinstrum.h\"\n");
        Ok(())
    }
    fn instrument_single_line(&mut self, row: usize) -> Result<()> {
        // todo
        let filename = self.filename_to_identifier();
        self.buffer
            .push_str(&format!("++instrumentation_{filename}[{row}];\n"));
        self.lines_instrumented.insert(row);
        Ok(())
    }

    pub fn result(&self) -> &str {
        &self.buffer
    }
}
