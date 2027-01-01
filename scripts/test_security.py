import unittest
from copy import deepcopy

import security


class Controls(unittest.TestCase):
    def test_rules(self):
        policy = security.plan(456)
        security.verify(policy, 456)
        gate, safety, tags, creation = policy["rulesets"]
        self.assertEqual(gate["conditions"]["ref_name"]["include"], ["refs/heads/main"])
        checks = next(rule for rule in gate["rules"] if rule["type"] == "required_status_checks")
        self.assertEqual(checks["parameters"]["required_status_checks"],
                         [{"context": "Unified CI", "integration_id": 15368}])
        self.assertEqual(tags["conditions"]["ref_name"]["include"],
                         ["refs/tags/overlays/v*", "refs/tags/insights/v*"])
        self.assertEqual({r["type"] for r in safety["rules"]}, {"deletion", "non_fast_forward"})
        self.assertEqual({r["type"] for r in tags["rules"]}, {"deletion", "update"})
        self.assertEqual(creation["rules"], [{"type": "creation"}])
        for rule in (gate, creation):
            self.assertEqual(rule["bypass_actors"], [
                {"actor_type": "Integration", "actor_id": 456, "bypass_mode": "always"}])
        for rule in (safety, tags):
            self.assertEqual(rule["bypass_actors"], [])
        def parameters(ruleset, kind):
            return next(rule["parameters"] for rule in ruleset["rules"] if rule["type"] == kind)

        for case, edit in {
            "unresolved": lambda r: parameters(r[0], "pull_request").update(
                required_review_thread_resolution=False),
            "stale": lambda r: parameters(r[0], "required_status_checks").update(
                strict_required_status_checks_policy=False),
            "wrong app": lambda r: r[0]["bypass_actors"][0].update(actor_id=789),
            "disabled": lambda r: r[1].update(enforcement="disabled"),
            "missing tags": lambda r: r[2]["conditions"]["ref_name"]["include"].pop(),
            "role bypass": lambda r: r[2]["bypass_actors"].append({"actor_type": "RepositoryRole"}),
        }.items():
            with self.subTest(case=case):
                changed = deepcopy(policy)
                edit(changed["rulesets"])
                with self.assertRaises(ValueError):
                    security.verify(changed, 456)
        for invalid in (0, -1, 15368):
            with self.assertRaises(ValueError):
                security.plan(invalid)

    def test_environments(self):
        policy = security.plan(456)
        for name in ("production", "release", "signing"):
            env = policy["environments"][name]
            self.assertEqual(env["policies"], [{"type": "branch", "name": "main"}])
            self.assertFalse(env["settings"]["can_admins_bypass"])
            for event, ref, allowed in [
                ("push", "refs/heads/main", True),
                ("workflow_dispatch", "refs/heads/main", True),
                ("pull_request", "refs/pull/3/merge", False),
                ("pull_request_target", "refs/heads/main", False),
                ("push", "refs/heads/main-extra", False),
                ("push", "refs/tags/main", False),
            ]:
                self.assertEqual(security.permits(policy, event, ref, name, name), allowed)
            for other in policy["environments"]:
                if other != name:
                    self.assertFalse(security.permits(policy, "push", "refs/heads/main", name, other))
            changed = deepcopy(policy)
            changed["environments"][name]["policies"].append({"type": "branch", "name": "*"})
            with self.assertRaises(ValueError):
                security.verify(changed, 456)

    def test_scanning(self):
        policy = security.plan(456)
        for key in ("secret_scanning", "secret_scanning_push_protection",
                    "dependabot_alerts", "codeql_default_setup"):
            self.assertTrue(policy["scanning"][key])
            changed = deepcopy(policy)
            changed["scanning"][key] = False
            with self.assertRaises(ValueError):
                security.verify(changed, 456)
        self.assertFalse(policy["allow_auto_merge"])
        self.assertEqual(policy["actions"], {"default_workflow_permissions": "read",
                                            "can_approve_pull_request_reviews": False})

    def test_dependabot(self):
        config = security.load(".github/dependabot.yml")
        security.dependabot(config)
        self.assertEqual(len(config["updates"]), 6)
        for part, change in [("schedule", {"timezone": "UTC"}), ("schedule", {"time": "17:00"}),
                             ("schedule", {"interval": "weekly"}), ("groups", {})]:
            changed = deepcopy(config)
            changed["updates"][-1][part] = {**changed["updates"][-1][part], **change} if change else {}
            with self.assertRaises(ValueError):
                security.dependabot(changed)
        config["updates"].pop()
        with self.assertRaises(ValueError):
            security.dependabot(config)

    def test_privileges(self):
        ci = security.load(".github/workflows/ci.yml")
        security.workflow(ci)
        for override in [{"permissions": {"id-token": "write"}}, {"environment": "signing"},
                         {"secrets": "inherit"}, {"env": {"KEY": "${{ secrets.KEY }}"}},
                         {"permissions": "write-all"}]:
            changed = deepcopy(ci)
            changed["jobs"]["insights"].update(override)
            with self.assertRaises(ValueError):
                security.workflow(changed)
        ci["on"] = "pull_request_target"
        with self.assertRaises(ValueError):
            security.workflow(ci)

    def test_audits(self):
        ci = security.load(".github/workflows/ci.yml")
        security.workflow(ci)
        for job, term in [
            ("plan", "gitleaks git"), ("overlays", "cargo audit"),
            ("insights", "npm audit"), ("insights", "NuGetAuditMode=all"),
            ("insights", "driver-privacy-contract.py start"),
            ("insights", "playwright.privacy.config.ts"),
            ("insights", "driver-privacy-contract.py collect"),
        ]:
            with self.subTest(term=term):
                changed = deepcopy(ci)
                steps = changed["jobs"][job]["steps"]
                step = next(step for step in steps if term in step.get("run", ""))
                step["if"] = "false"
                with self.assertRaises(ValueError):
                    security.workflow(changed)
                steps.remove(step)
                with self.assertRaises(ValueError):
                    security.workflow(changed)

    def test_gate(self):
        ci = security.load(".github/workflows/ci.yml")
        for job, changes in [
            ("gate", {"name": "Other"}),
            ("gate", {"needs": ["plan", "overlays", "site"]}),
            ("insights", {"if": "false"}),
            ("plan", {"if": "false"}),
        ]:
            changed = deepcopy(ci)
            changed["jobs"][job].update(changes)
            with self.subTest(job=job), self.assertRaises(ValueError):
                security.workflow(changed)

    def test_insights_deployment(self):
        config = security.load(".github/workflows/main.yml")
        security.automation(config)
        jobs = config["jobs"]
        deploy = jobs["deploy-insights"]
        self.assertEqual(deploy["needs"], "validate-insights")
        self.assertEqual(deploy["concurrency"], {"group": "insights-rehearsal", "cancel-in-progress": "false"})
        self.assertEqual(config["on"], {"push": {"branches": ["main"]}})
        self.assertEqual(jobs["validate-insights"]["needs"], "verify")
        self.assertIn("needs.verify.outputs.version != ''", jobs["validate-insights"]["if"])
        for job in ("verify", "validate-insights"):
            self.assertNotIn("id-token", jobs[job].get("permissions", config["permissions"]))
        for field, value in [("environment", "production"), ("needs", "verify"),
                             ("permissions", {"contents": "write", "id-token": "write"}),
                             ("if", "always()")]:
            changed = deepcopy(config)
            changed["jobs"]["deploy-insights"][field] = value
            with self.subTest(field=field), self.assertRaises(ValueError):
                security.automation(changed)

    def test_privileged_workflows(self):
        for environment in ("production", "release", "signing"):
            job = {"environment": environment, "if": "github.ref == 'refs/heads/main'",
                   "permissions": {"id-token": "write"}, "steps": [{"run": "echo rehearsal"}]}
            config = {"on": {"push": {"branches": ["main"]}, "workflow_dispatch": ""},
                      "permissions": {"contents": "read"}, "jobs": {"example": job}}
            security.automation(config)
            for field, value in [("if", "always()"), ("environment", "shared"),
                                 ("environment", None), ("if", "startsWith(github.ref, 'refs/heads/main')")]:
                changed = deepcopy(config)
                changed["jobs"]["example"][field] = value
                with self.assertRaises(ValueError):
                    security.automation(changed)
            for event in ("pull_request_target", "schedule", "pull_request", "workflow_run"):
                with self.subTest(event=event), self.assertRaises(ValueError):
                    security.automation({**config, "on": {**config["on"], event: ""}})

    def test_disabled_commands(self):
        ci = security.load(".github/workflows/ci.yml")
        for command in ("# cargo audit", "echo cargo audit", "cargo audit || true"):
            changed = deepcopy(ci)
            steps = changed["jobs"]["overlays"]["steps"]
            step = next(step for step in steps if step.get("run") == "cargo audit")
            step["run"] = command
            with self.assertRaises(ValueError):
                security.workflow(changed)

    def test_merge_authority(self):
        config = {"on": "schedule", "jobs": {"bot": {"steps": [{"run": "gh pr merge --auto"}]}}}
        with self.assertRaises(ValueError):
            security.automation(config)
        policy = security.plan(456)
        for change in ({"allow_auto_merge": True}, {"actions": {
            "default_workflow_permissions": "read", "can_approve_pull_request_reviews": True}}):
            with self.assertRaises(ValueError):
                security.verify({**policy, **change}, 456)
