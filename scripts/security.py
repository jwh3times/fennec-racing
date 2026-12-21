"""Offline GitHub control plan and checks. Never reads credentials or writes settings."""
import json
from pathlib import Path

import yaml

ACTIONS = 15368


def load(path):
    # Keep workflow keys such as "on" and times as text.
    return yaml.load(Path(path).read_text(encoding="utf-8"), Loader=yaml.BaseLoader)


def dependabot(config):
    expected = {
        "cargo": "/products/overlays",
        "nuget": "/products/insights",
        "npm": "/products/insights/web",
        "docker": "/products/insights",
        "docker-compose": "/products/insights",
        "github-actions": "/",
    }
    updates = config["updates"]
    if config["version"] != "2" or len(updates) != len(expected):
        raise ValueError("Missing Dependabot coverage")
    for item in updates:
        name = item["package-ecosystem"]
        if item["directory"] != expected.pop(name, None):
            raise ValueError("Unexpected Dependabot scope " + name)
        if item["schedule"] != {"interval": "daily", "time": "05:00", "timezone": "America/New_York"}:
            raise ValueError("Unexpected Dependabot schedule " + name)
        groups = list(item["groups"].values())
        for kind in ("version-updates", "security-updates"):
            if {"applies-to": kind, "patterns": ["*"]} not in groups:
                raise ValueError("Missing Dependabot group " + name)


def plan(app):
    if type(app) is not int or app <= 0 or app == ACTIONS:
        raise ValueError("Expected the dedicated release App ID")

    def ruleset(name, target, rules, bypass=False):
        refs = ["refs/heads/main"] if target == "branch" else [
            "refs/tags/overlays/v*", "refs/tags/insights/v*"]
        return {
            "name": name, "target": target, "enforcement": "active",
            "conditions": {"ref_name": {"include": refs, "exclude": []}},
            "rules": rules,
            "bypass_actors": [{"actor_type": "Integration", "actor_id": app,
                               "bypass_mode": "always"}] if bypass else [],
        }

    return {"rulesets": [
        ruleset("Main review", "branch", [
            {"type": "pull_request", "parameters": {
                "required_review_thread_resolution": True,
                "required_approving_review_count": 0,
                "dismiss_stale_reviews_on_push": False,
                "require_code_owner_review": False,
                "require_last_push_approval": False,
            }},
            {"type": "required_status_checks", "parameters": {
                "strict_required_status_checks_policy": True,
                "required_status_checks": [{"context": "Unified CI", "integration_id": ACTIONS}],
            }},
        ], bypass=True),
        ruleset("Main history", "branch", [{"type": "deletion"}, {"type": "non_fast_forward"}]),
        ruleset("Immutable product tags", "tag", [{"type": "deletion"}, {"type": "update"}]),
        ruleset("Create product tags", "tag", [{"type": "creation"}], bypass=True),
    ], "environments": {
        name: {
            "settings": {"can_admins_bypass": False, "deployment_branch_policy": {
                "protected_branches": False, "custom_branch_policies": True}},
            "policies": [{"type": "branch", "name": "main"}],
        }
        for name in ("production", "release", "signing")
    }, "scanning": {
        "secret_scanning": True, "secret_scanning_push_protection": True,
        "dependabot_alerts": True, "codeql_default_setup": True,
    }, "actions": {
        "default_workflow_permissions": "read", "can_approve_pull_request_reviews": False,
    }, "allow_auto_merge": False}


def permits(snapshot, event, ref, environment, privilege):
    """Model the combined workflow guard and environment branch policy for rehearsal."""
    env = snapshot["environments"].get(environment)
    return (event in ("push", "workflow_dispatch") and environment == privilege
            and env is not None and ref == "refs/heads/main"
            and env["policies"] == [{"type": "branch", "name": "main"}])


def verify(snapshot, app):
    expected = plan(app)
    for key, value in expected.items():
        if json.dumps(snapshot.get(key), sort_keys=True) != json.dumps(value, sort_keys=True):
            raise ValueError(f"Control mismatch in {key}")


def workflow(ci):
    if ci["on"] != "pull_request" or ci["permissions"] != {"contents": "read"}:
        raise ValueError("Expected a read-only pull_request workflow")
    jobs = ci["jobs"]
    gate = jobs["gate"]
    if (gate.get("name") != "Unified CI" or gate.get("if") != "always()"
            or set(gate["needs"]) != {"plan", "overlays", "insights", "site"}
            or "if" in jobs["plan"]):
        raise ValueError("Unified CI must aggregate every PR")
    for product in ("overlays", "insights"):
        if jobs[product].get("if") != f"needs.plan.outputs.{product} == 'true'":
            raise ValueError("Unexpected audit routing for " + product)
    for name, job in jobs.items():
        if job.get("permissions", {}) not in ({}, {"contents": "read"}) or any(
            key in job for key in ("environment", "secrets", "uses", "continue-on-error")
        ):
            raise ValueError("Privileged or optional PR job " + name)
        for step in job["steps"]:
            if "continue-on-error" in step or step.get("uses", "").startswith("actions/checkout@") and (
                step.get("with", {}).get("persist-credentials") != "false"
            ):
                raise ValueError("Unsafe PR step " + name)
    if "secrets" in json.dumps(ci).lower() or "gh pr merge" in json.dumps(ci).lower():
        raise ValueError("PRs cannot use secrets or merge automatically")

    required = {
        "gate": ["node scripts/ci.mjs gate"],
        "plan": ["python3 -B scripts/security.py check", "gitleaks git --redact"],
        "overlays": ["cargo audit"],
        "insights": ["npm audit --audit-level=high", "NuGetAuditMode=all", "NU1900,NU1903,NU1904,NU1905",
                     "driver-privacy-contract.py start", "playwright.privacy.config.ts",
                     "driver-privacy-contract.py collect"],
    }
    for job, commands in required.items():
        scripts = [step["run"] for step in jobs[job]["steps"] if "run" in step and "if" not in step]
        for command in commands:
            if not any(command in script for script in scripts):
                raise ValueError("Missing required step " + command)


def check():
    dependabot(load(".github/dependabot.yml"))
    primary = Path(".github/workflows/ci.yml")
    workflow(load(primary))
    for path in primary.parent.glob("*.y*ml"):
        if path == primary:
            continue
        config = load(path)
        events = config["on"]
        if "pull_request" in str(events):
            workflow(config)


if __name__ == "__main__":
    import argparse

    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    commands.add_parser("check")
    commands.add_parser("plan").add_argument("app", type=int)
    audit = commands.add_parser("verify")
    audit.add_argument("app", type=int)
    audit.add_argument("snapshot")
    args = parser.parse_args()
    if args.command == "plan":
        print(json.dumps(plan(args.app), indent=2))
    elif args.command == "verify":
        verify(json.loads(Path(args.snapshot).read_text(encoding="utf-8")), args.app)
    else:
        check()
