import os
import re
import sys

# Patterns to scan for
patterns = [
    {"name": "Hardcoded Secret", "regex": r"(password|secret|key|token)\s*=\s*['\"][a-zA-Z0-9_\-\.]{8,}['\"]", "level": "CRITICAL"},
    {"name": "Rust Unsafe Block", "regex": r"unsafe\s*\{", "level": "HIGH"},
    {"name": "Dangerous JS Evaluation", "regex": r"eval\(", "level": "CRITICAL"},
    {"name": "React Dangerous HTML", "regex": r"dangerouslySetInnerHTML", "level": "HIGH"},
    {"name": "SQL Injection Risk", "regex": r"format!\(.*SELECT.*\{\}.*\)", "level": "HIGH"}, # Rust format! in query
    {"name": "Missing Auth Middleware (Route)", "regex": r"^(?!.*auth).*route\(.*?get\(", "level": "MEDIUM"},
    {"name": "Todo Comment", "regex": r"TODO:", "level": "LOW"},
    {"name": "Fixme Comment", "regex": r"FIXME:", "level": "LOW"},
]

def scan_file(filepath):
    findings = []
    try:
        with open(filepath, 'r', encoding='utf-8', errors='ignore') as f:
            lines = f.readlines()
            for i, line in enumerate(lines):
                for p in patterns:
                    if re.search(p["regex"], line, re.IGNORECASE):
                        # Filter out test files or intentional examples
                        findings.append({
                            "pattern": p["name"],
                            "level": p["level"],
                            "file": filepath,
                            "line": i + 1,
                            "content": line.strip()
                        })
    except Exception as e:
        print(f"Error scanning {filepath}: {e}")
    return findings

def scan_directory(root_dir):
    all_findings = []
    exclude_dirs = {'.git', 'target', 'node_modules', '.next', 'dist', 'build', 'env', 'venv'}
    
    for root, dirs, files in os.walk(root_dir):
        # Filter directories
        dirs[:] = [d for d in dirs if d not in exclude_dirs]
        
        for file in files:
            if file.endswith(('.rs', '.js', '.ts', '.tsx', '.py', '.sh', '.yml', '.env')):
                filepath = os.path.join(root, file)
                all_findings.extend(scan_file(filepath))
                
    return all_findings

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: python code_scanner.py <directory>")
        sys.exit(1)
        
    root_dir = sys.argv[1]
    results = scan_directory(root_dir)
    
    # Sort by criticality (CRITICAL > HIGH > MEDIUM > LOW)
    priority = {"CRITICAL": 0, "HIGH": 1, "MEDIUM": 2, "LOW": 3}
    results.sort(key=lambda x: priority.get(x["level"], 4))
    
    print(f"--- Security Code Scan Report ---\n")
    if not results:
        print("No issues found.")
    else:
        for r in results:
            print(f"[{r['level']}] {r['pattern']} in {r['file']}:{r['line']}")
            print(f"    Code: {r['content'][:100]}")
    
    # Check for specific hard failures
    criticals = [r for r in results if r["level"] == "CRITICAL"]
    if criticals:
        sys.exit(1) # Fail if criticals found
