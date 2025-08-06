use std::path::Path;
use std::fs;
use swc_common::{
    errors::{Handler, EmitterWriter},
    sync::Lrc,
    SourceMap,
};
use swc_ecma_parser::{lexer::Lexer, Parser, StringInput, Syntax};
use swc_ecma_ast::{CallExpr, Callee, DebuggerStmt, ImportDecl, ImportSpecifier, Ident};
use swc_ecma_visit::{Visit, VisitWith};
use serde::{Serialize, Deserialize};
use std::collections::HashMap;

#[derive(Debug, Serialize, Deserialize)]
pub struct CodeIssue {
    pub issue_type: String,
    pub description: String,
    pub line: usize,
    pub column: usize,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FileAnalysis {
    pub path: String,
    pub issues: Vec<CodeIssue>,
}

pub fn analyze_file(file_path: &str) -> Result<FileAnalysis, String> {
    let path = Path::new(file_path);
    let source_code = fs::read_to_string(path)
        .map_err(|e| format!("Failed to read file: {}", e))?;

    let cm: Lrc<SourceMap> = Lrc::new(SourceMap::default());
    let emitter = EmitterWriter::new(
        Box::new(std::io::stderr()),
        Some(cm.clone()),
        false,
        true,
    );
    let handler = Handler::with_emitter(true, false, Box::new(emitter));

    let fm = cm.new_source_file(
        swc_common::FileName::Real(path.to_path_buf()).into(),
        source_code,
    );

    let lexer = Lexer::new(
        // We need to detect syntax based on file extension.
        // For now, let's default to TypeScript.
        Syntax::Typescript(Default::default()),
        Default::default(),
        StringInput::from(&*fm),
        None,
    );

    let mut parser = Parser::new_from(lexer);

    let module = match parser.parse_module() {
        Ok(module) => module,
        Err(e) => {
            return Err(format!("Failed to parse file: {:?}", e));
        }
    };

    let mut visitor = IssueVisitor::new(cm.clone());
    visitor.visit_module(&module);

    let mut issues = visitor.issues;

    for import in visitor.imports.values() {
        if !import.used {
            let loc = cm.lookup_char_pos(import.span.lo());
            issues.push(CodeIssue {
                issue_type: "unused-import".to_string(),
                description: format!("Unused import: {}", import.source),
                line: loc.line,
                column: loc.col_display,
            });
        }
    }

    Ok(FileAnalysis {
        path: file_path.to_string(),
        issues,
    })
}

#[derive(Debug, Clone)]
struct ImportInfo {
    source: String,
    span: swc_common::Span,
    used: bool,
}

struct IssueVisitor {
    issues: Vec<CodeIssue>,
    source_map: Lrc<SourceMap>,
    imports: HashMap<String, ImportInfo>,
    // We also need to track declared variables
}

impl IssueVisitor {
    fn new(source_map: Lrc<SourceMap>) -> Self {
        Self {
            issues: vec![],
            source_map,
            imports: HashMap::new(),
        }
    }
}

impl Visit for IssueVisitor {
    fn visit_call_expr(&mut self, call_expr: &CallExpr) {
        if let Callee::Expr(expr) = &call_expr.callee {
            if let Some(member_expr) = expr.as_member() {
                if let Some(ident) = member_expr.obj.as_ident() {
                    if ident.sym.to_string() == "console" {
                        let loc = self.source_map.lookup_char_pos(call_expr.span.lo());
                        self.issues.push(CodeIssue {
                            issue_type: "console-log".to_string(),
                            description: "Console statement found".to_string(),
                            line: loc.line,
                            column: loc.col_display,
                        });
                    }
                }
            }
        }
        call_expr.visit_children_with(self);
    }

    fn visit_debugger_stmt(&mut self, debugger_stmt: &DebuggerStmt) {
        let loc = self.source_map.lookup_char_pos(debugger_stmt.span.lo());
        self.issues.push(CodeIssue {
            issue_type: "debugger".to_string(),
            description: "Debugger statement found".to_string(),
            line: loc.line,
            column: loc.col_display,
        });
        debugger_stmt.visit_children_with(self);
    }

    fn visit_import_decl(&mut self, import_decl: &ImportDecl) {
        let source = import_decl.src.value.to_string();
        for specifier in &import_decl.specifiers {
            let local_name = match specifier {
                ImportSpecifier::Named(named) => named.local.sym.to_string(),
                ImportSpecifier::Default(default) => default.local.sym.to_string(),
                ImportSpecifier::Namespace(ns) => ns.local.sym.to_string(),
            };
            self.imports.insert(
                local_name,
                ImportInfo {
                    source: source.clone(),
                    span: import_decl.span,
                    used: false,
                },
            );
        }
        import_decl.visit_children_with(self);
    }

    fn visit_ident(&mut self, ident: &Ident) {
        if self.imports.contains_key(&ident.sym.to_string()) {
            if let Some(import_info) = self.imports.get_mut(&ident.sym.to_string()) {
                import_info.used = true;
            }
        }
        ident.visit_children_with(self);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_works() {
        // I will write a test case here later.
        // For now, I'll just check if it compiles.
    }
}
