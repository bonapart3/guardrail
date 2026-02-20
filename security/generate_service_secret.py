#!/usr/bin/env python3
"""
Service-to-Service Authentication Middleware Generator

Generates shared secrets for internal service authentication.
This provides defense-in-depth by ensuring even if the API Gateway is bypassed,
internal services validate requests using a shared secret.
"""

import secrets
import os

def generate_service_secret():
    """Generate a cryptographically secure service secret."""
    return secrets.token_hex(32)

def main():
    print("Generating Service-to-Service Authentication Secrets...")
    print("=" * 60)
    
    # Generate a shared secret for all internal
    #  services
    service_secret = generate_service_secret()
    
    print("\n# Add these to your .env file:")
    print(f"SERVICE_AUTH_SECRET={service_secret}")
    
    print("\n# This secret should be used by:")
    print("# - API Gateway (to sign requests to internal services)")
    print("# - All internal services (to validate incoming requests)")
    
    print("\n" + "=" * 60)
    print("✅ Secret generated successfully!")
    print("\nNext steps:")
    print("1. Add SERVICE_AUTH_SECRET to .env")
    print("2. Update API Gateway to include X-Service-Auth header")
    print("3. Update internal services to validate X-Service-Auth header")
    
    return service_secret

if __name__ == "__main__":
    secret = main()
