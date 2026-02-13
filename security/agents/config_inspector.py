import os
import yaml
import sys

def check_docker_compose(filepath):
    findings = []
    try:
        with open(filepath, 'r') as f:
            data = yaml.safe_load(f)
            
        services = data.get('services', {})
        for name, svc in services.items():
            # Check privileged mode
            if svc.get('privileged'):
                findings.append(f"[HIGH] Service '{name}' runs in privileged mode")
            
            # Check port exposure
            ports = svc.get('ports', [])
            for p in ports:
                if isinstance(p, str) and ':' in p and not p.startswith('127.0.0.1'):
                    findings.append(f"[MEDIUM] Service '{name}' exposes public port: {p}")
                elif isinstance(p, int): # Assume public if simple int
                    findings.append(f"[MEDIUM] Service '{name}' exposes public port: {p}")

            # Check for generic weak passwords in env
            env = svc.get('environment', [])
            if isinstance(env, list):
                for e in env:
                    if "password=msg" in e.lower() or "secret=msg" in e.lower():
                        findings.append(f"[LOW] Service '{name}' sets secrets in plain text env vars")
            elif isinstance(env, dict):
                for k, v in env.items():
                    if "password" in k.lower() or "secret" in k.lower():
                        if v and len(v) < 8:
                            findings.append(f"[HIGH] Service '{name}' uses weak password/secret in env: {k}")

    except Exception as e:
        findings.append(f"[ERROR] Failed to parse {filepath}: {e}")
        
    return findings

def check_env_file(filepath):
    findings = []
    try:
        with open(filepath, 'r') as f:
            for line in f:
                if line.strip() and not line.startswith('#'):
                    if '=' in line:
                        key, val = line.split('=', 1)
                        if "password" in key.lower() or "secret" in key.lower():
                            val = val.strip()
                            if val and len(val) < 8:
                                findings.append(f"[HIGH] Weak secret in {filepath}: {key} (length < 8)")
                            if val == "admin" or val == "password":
                                findings.append(f"[CRITICAL] Default credentials in {filepath}: {key}={val}")
    except Exception as e:
        pass
    return findings

if __name__ == "__main__":
    if len(sys.argv) < 2:
        print("Usage: python config_inspector.py <root_dir>")
        sys.exit(1)
        
    root = sys.argv[1]
    
    # Check Docker Compose
    compose_path = os.path.join(root, 'infrastructure', 'docker-compose.yml')
    if os.path.exists(compose_path):
        print(f"Scanning {compose_path}...")
        results = check_docker_compose(compose_path)
        for r in results:
            print(r)
    
    # Check .env
    env_path = os.path.join(root, '.env')
    if os.path.exists(env_path):
        print(f"Scanning {env_path}...")
        results = check_env_file(env_path)
        for r in results:
            print(r)
            
    # Exit code
    if any("CRITICAL" in r for r in results):
        sys.exit(1)
