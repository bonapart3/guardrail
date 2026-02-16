#!/usr/bin/env python3
"""
Security Validation Script
Runs all security sub-agents and validates hardening measures.
"""

import subprocess
import sys
import os

def run_check(name, command, cwd="."):
    """Run a security check and report results."""
    print(f"\n{'='*60}")
    print(f"Running: {name}")
    print(f"{'='*60}")
    
    try:
        result = subprocess.run(
            command,
            shell=True,
            cwd=cwd,
            capture_output=True,
            text=True,
            timeout=30
        )
        
        print(result.stdout)
        if result.stderr:
            print("STDERR:", result.stderr)
        
        return result.returncode == 0
    except subprocess.TimeoutExpired:
        print(f"❌ {name} timed out")
        return False
    except Exception as e:
        print(f"❌ {name} failed: {e}")
        return False

def main():
    checks = [
        ("Code Scanner", "python security/agents/code_scanner.py ."),
        ("Config Inspector", "python security/agents/config_inspector.py ."),
        ("Port Binding Check", "docker compose -f infrastructure/docker-compose.yml config | grep '127.0.0.1'"),
    ]
    
    results = {}
    for name, cmd in checks:
        results[name] = run_check(name, cmd)
    
    print(f"\n{'='*60}")
    print("SECURITY VALIDATION SUMMARY")
    print(f"{'='*60}")
    
    for name, passed in results.items():
        status = "✅ PASS" if passed else "❌ FAIL"
        print(f"{status} - {name}")
    
    all_passed = all(results.values())
    if all_passed:
        print("\n🎉 All security checks passed!")
        return 0
    else:
        print("\n⚠️  Some security checks failed. Review output above.")
        return 1

if __name__ == "__main__":
    sys.exit(main())
