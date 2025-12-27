# GitHub Pages Deployment Setup Guide

## Overview

This repository is configured to automatically deploy documentation to GitHub Pages at the custom domain **veridicus.io**.

## What's Been Set Up

### 1. GitHub Actions Workflow (`.github/workflows/pages.yml`)
- Automatically triggers on push to `main` branch
- Can also be manually triggered via GitHub UI
- Builds and deploys documentation from `docs/` directory
- Creates a beautiful landing page with navigation
- Properly configured with GitHub Pages permissions

### 2. Domain Configuration (`docs/CNAME`)
- Contains the custom domain: `veridicus.io`
- Automatically copied to deployment during build

### 3. Jekyll Bypass (`docs/.nojekyll`)
- Prevents GitHub from processing files with Jekyll
- Ensures all files are deployed as-is

### 4. Documentation (`docs/README.md`)
- Complete setup and troubleshooting guide
- DNS configuration instructions
- Local development guide

## How to Complete the Setup

### Step 1: Merge This PR
Merge this pull request to the `main` branch to enable the workflow.

### Step 2: Enable GitHub Pages
1. Go to repository **Settings** → **Pages**
2. Under "Build and deployment":
   - **Source**: Select "GitHub Actions" (not "Deploy from a branch")
3. Click **Save**

### Step 3: Configure DNS for veridicus.io
At your domain registrar (wherever veridicus.io is registered), add these DNS records:

```
Type: A
Name: @ (or leave blank for root domain)
Value: 185.199.108.153

Type: A
Name: @
Value: 185.199.109.153

Type: A
Name: @
Value: 185.199.110.153

Type: A
Name: @
Value: 185.199.111.153
```

For `www.veridicus.io` subdomain, add:
```
Type: CNAME
Name: www
Value: bonapart3.github.io
```

**Note**: DNS changes can take 24-48 hours to propagate fully.

### Step 4: Configure Custom Domain in GitHub
1. Go to repository **Settings** → **Pages**
2. Under "Custom domain", enter: `veridicus.io`
3. Click **Save**
4. Wait for DNS check to complete (green checkmark)
5. Enable "**Enforce HTTPS**" (recommended)

### Step 5: Trigger First Deployment
After merging to main, the workflow will automatically run. You can also:
1. Go to **Actions** tab
2. Select "Deploy GitHub Pages" workflow
3. Click "Run workflow" → "Run workflow"

## Verify Deployment

Once deployed, visit:
- https://veridicus.io (main site)
- https://www.veridicus.io (www subdomain)

The site should show the GuardRail documentation landing page with links to:
- Architecture documentation
- Deployment guide
- Project plan
- Progress tracking
- TODO list

## Updating the Site

To update content:
1. Edit files in the `docs/` directory
2. Commit and push to `main` branch
3. GitHub Actions will automatically rebuild and deploy
4. Changes live in 2-3 minutes

## Old Pages Cleanup

This workflow automatically replaces all content on each deployment, so old pages are effectively deleted. Each deployment is a fresh build from the `docs/` directory.

## Troubleshooting

### Site not loading
- Check DNS propagation: `nslookup veridicus.io`
- Verify GitHub Pages is enabled in Settings
- Check Actions tab for workflow errors

### DNS issues
- Allow 24-48 hours for DNS propagation
- Use DNS checker: https://dnschecker.org
- Verify A records point to correct IPs

### Deployment fails
- Check Actions tab for error logs
- Ensure GitHub Pages is set to "GitHub Actions" source
- Verify repository permissions

### HTTPS certificate error
- Wait 24 hours after DNS setup
- Disable and re-enable "Enforce HTTPS" in Settings
- Certificate auto-generates once DNS is verified

## Manual Deployment

If automatic deployment fails, you can manually deploy:
1. Go to **Actions** tab
2. Select latest failed run
3. Click "Re-run all jobs"

Or trigger a new run:
1. Make a small change to any file in `docs/`
2. Commit and push to `main`

## Files Modified/Created

- ✅ `.github/workflows/pages.yml` - Deployment workflow
- ✅ `docs/CNAME` - Custom domain configuration
- ✅ `docs/.nojekyll` - Jekyll bypass
- ✅ `docs/README.md` - Documentation guide
- ✅ `GITHUB_PAGES_SETUP.md` - This setup guide

## Support

For issues or questions:
1. Check the [GitHub Pages documentation](https://docs.github.com/en/pages)
2. Review workflow logs in Actions tab
3. See troubleshooting section above
