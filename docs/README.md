# Documentation

This directory contains comprehensive documentation for WoW Global Check's JSON output functionality.

## Files

### Schema and Examples

- **[json-schema.json](json-schema.json)** - Formal JSON schema for output validation
- **[examples/output-example.json](examples/output-example.json)** - Example output with multiple issues
- **[examples/output-clean.json](examples/output-clean.json)** - Example output with no issues found

### Validation Scripts

- **[../scripts/validate-json.py](../scripts/validate-json.py)** - Python validation script
- **[../scripts/validate-json.sh](../scripts/validate-json.sh)** - Shell validation script

## Quick Start

### Validate JSON Output

```bash
# Using the shell script (auto-detects tools)
./scripts/validate-json.sh results.json

# Using Python directly
python scripts/validate-json.py results.json

# Using ajv-cli (if installed)
ajv validate -s docs/json-schema.json -d results.json
```

### Process Results

```bash
# Get issue count
cat results.json | jq '.summary.total_issues'

# List global variables
cat results.json | jq -r '.issues[].metadata.global_name' | sort | uniq

# Find problematic files
cat results.json | jq -r '.issues[] | "\(.file): \(.metadata.total_occurrences)"'
```

## Integration Examples

The documentation includes complete examples for:

- **GitHub Actions** - Automated checks with annotations
- **GitLab CI** - Pipeline integration with artifacts
- **Jenkins** - Pipeline processing and archiving
- **Command line tools** - jq, Python, Node.js processing

## Schema Validation

The JSON output follows a strict schema to ensure consistency and enable tooling integration. The schema supports:

- **Backward compatibility** - Version tracking for schema changes
- **Standard format** - Compatible with popular linter tools
- **Rich metadata** - Detailed information about global variable usage
- **Validation tools** - Multiple validation options for different environments

## Future Enhancements

Planned improvements include:

- Precise column number tracking
- Multiple severity levels
- Additional rule types beyond global variables
- Performance metrics in output
- Automated fix suggestions
