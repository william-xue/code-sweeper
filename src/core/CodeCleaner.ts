import { execFileSync } from 'child_process';
import fs from 'fs-extra';
import path from 'path';
import fg from 'fast-glob';
import { CleanOptions, AnalysisResult, CleanResult, FileAnalysis } from '../types/index.js';
import { Logger } from '../utils/Logger.js';

export class CodeCleaner {
  private options: CleanOptions;
  private logger: Logger;

  constructor(options: CleanOptions) {
    this.options = options;
    this.logger = new Logger();
  }

  async analyze(): Promise<AnalysisResult> {
    const files = await this.getTargetFiles();
    const result: AnalysisResult = {
      totalFiles: files.length,
      filesWithIssues: 0,
      issues: [],
      unusedImports: 0,
      unusedVariables: 0,
      consoleStatements: 0,
      debuggerStatements: 0,
      fileDetails: []
    };

    for (const filePath of files) {
      try {
        const fileAnalysis = await this.analyzeFile(filePath);
        if (fileAnalysis.issues.length > 0) {
          result.filesWithIssues++;
          result.issues.push(...fileAnalysis.issues);
          result.fileDetails?.push(fileAnalysis);
        }

        // Count issue types
        fileAnalysis.issues.forEach(issue => {
          switch (issue.type) {
            case 'unused-import':
              result.unusedImports++;
              break;
            case 'unused-variable':
              result.unusedVariables++;
              break;
            case 'console-log':
              result.consoleStatements++;
              break;
            case 'debugger':
              result.debuggerStatements++;
              break;
          }
        });
      } catch (error) {
        this.logger.warn(`Failed to analyze ${filePath}: ${error instanceof Error ? error.message : String(error)}`);
      }
    }

    return result;
  }

  async clean(): Promise<CleanResult> {
    this.logger.warn('The `clean` command is not yet implemented in the Rust version.');
    return {
      filesModified: 0,
      issuesFixed: 0,
      linesRemoved: 0,
      changes: []
    };
  }

  private async getTargetFiles(): Promise<string[]> {
    const patterns = this.options.include;
    this.logger.info(`Patterns: ${JSON.stringify(patterns)}`);
    const ignore = this.options.exclude;

    const files = await fg(patterns, {
      cwd: this.options.path,
      ignore,
      absolute: true,
      onlyFiles: true
    });

    return files.filter(file => this.isValidFile(file));
  }

  private isValidFile(filePath: string): boolean {
    const ext = path.extname(filePath);
    const validExtensions = ['.js', '.ts', '.jsx', '.tsx', '.vue'];
    return validExtensions.includes(ext);
  }

  private async analyzeFile(filePath: string): Promise<FileAnalysis> {
    const rustBinaryPath = path.resolve(process.cwd(), 'rust-core', 'target', 'release', 'code-sweeper-rust');

    try {
      const output = execFileSync(rustBinaryPath, [filePath], { encoding: 'utf-8' });
      const analysis = JSON.parse(output);

      const content = await fs.readFile(filePath, 'utf-8');

      return {
        path: analysis.path,
        issues: analysis.issues.map((issue: any) => ({
          type: issue.issue_type,
          description: issue.description,
          line: issue.line,
          column: issue.column,
          severity: 'warning',
          fixable: true,
          rule: 'rust-analyzer'
        })),
        issueCount: analysis.issues.length,
        size: content.length,
        linesOfCode: content.split('\n').length,
      };
    } catch (error) {
      this.logger.warn(`Failed to analyze ${filePath} with Rust binary: ${error}`);
      // Fallback or re-throw? For now, just return an empty analysis.
      return {
        path: filePath,
        issues: [],
        issueCount: 0,
        size: 0,
        linesOfCode: 0,
      };
    }
  }

}