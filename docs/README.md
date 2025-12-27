# GitHub Pages Deployment

This directory contains the documentation that is automatically deployed to GitHub Pages at [veridicus.io](https://veridicus.io).

## Files

- **CNAME** - Custom domain configuration for GitHub Pages (veridicus.io)
- **.nojekyll** - Tells GitHub Pages not to use Jekyll processing
- **ARCHITECTURE.md** - System architecture documentation
- **DEPLOYMENT.md** - Deployment guide
- **PLAN.md** - Project plan and requirements
- **PROGRESS.md** - Development progress tracking
- **TODO.md** - Task list and roadmap

## Deployment

The site is automatically deployed when changes are pushed to the `main` branch via the GitHub Actions workflow at `.github/workflows/pages.yml`.

### Manual Deployment

You can trigger a manual deployment by:
1. Going to Actions tab in GitHub
2. Selecting "Deploy GitHub Pages" workflow
3. Clicking "Run workflow"

## Custom Domain Setup

The custom domain `veridicus.io` is configured via the `CNAME` file. To use this domain:

1. **DNS Configuration**: Add the following DNS records at your domain registrar:
   ```
   Type: A
   Name: @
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

2. **GitHub Pages Configuration**: 
   - Go to repository Settings → Pages
   - Ensure "Source" is set to "GitHub Actions"
   - The custom domain should show as `veridicus.io`
   - Enable "Enforce HTTPS"

## Local Preview

To preview the documentation locally, you can use any static file server:

```bash
# Using Python
cd docs
python3 -m http.server 8000

# Using Node.js
npx http-server docs -p 8000
```

Then visit http://localhost:8000

## Updating Content

To update the documentation:

1. Edit the markdown files in this directory
2. Commit and push to the `main` branch
3. GitHub Actions will automatically rebuild and deploy the site
4. Changes will be live at veridicus.io in a few minutes

## Troubleshooting

If the site doesn't update:
1. Check the Actions tab for workflow status
2. Verify DNS settings are correct
3. Clear your browser cache
4. Check GitHub Pages settings in repository Settings
