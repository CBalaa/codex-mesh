#!/usr/bin/env python3
"""Real remote native fork/settings/archive/diff/capability integration checks.

Uses only healthy project-owned acceptance Sessions and a new authorized remote
Git fixture. Starts no model turns, never stops services, and does not change the
source Session's model, permissions, history or working directory.
"""

import argparse
import asyncio
import base64
import datetime
import hashlib
import importlib.util
import json
import os
from pathlib import Path
import shlex
import subprocess
import sys
import time
import uuid

ROOT = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location("mesh_router_lifecycle", ROOT / "scripts/native-router-probe.py")
router = importlib.util.module_from_spec(spec)
spec.loader.exec_module(router)


def history_hash(thread):
    raw = json.dumps(thread.get("turns", []), sort_keys=True, separators=(",", ":"))
    return hashlib.sha256(raw.encode()).hexdigest()


def safety(response):
    return {key: response.get(key) for key in ("approvalPolicy", "approvalsReviewer", "sandbox")}


REMOTE_GIT_FIXTURE = r'''
import hashlib,json,os,pathlib,subprocess,sys
root,nonce=sys.argv[1:]
root=pathlib.Path(root).resolve(strict=True)
repo=root/('native-lifecycle-'+nonce)
repo.mkdir(mode=0o700)
assert repo.resolve().parent==root
def git(*args):
    return subprocess.check_output(['git','-c','core.hooksPath=/dev/null','-c','core.fsmonitor=false',*args],cwd=repo,text=True,stderr=subprocess.PIPE).strip()
git('init','--initial-branch=main')
file=repo/'fixture.txt'
file.write_text('before-'+nonce+'\n')
git('add','--','fixture.txt')
git('-c','user.name=Codex Mesh Test','-c','user.email=codex-mesh-test@invalid','commit','--no-gpg-sign','-m','Isolated Mesh fixture')
sha=git('rev-parse','HEAD')
# A purely local origin and local remote-tracking ref satisfy the actual
# gitDiffToRemote ancestry contract without any network publication/fetch.
git('remote','add','origin',str(repo))
git('update-ref','refs/remotes/origin/main',sha)
git('symbolic-ref','refs/remotes/origin/HEAD','refs/remotes/origin/main')
git('config','branch.main.remote','origin')
git('config','branch.main.merge','refs/heads/main')
file.write_text('after-'+nonce+'\n')
raw=file.read_bytes()
diff=git('diff','--no-ext-diff','--no-textconv','HEAD','--','fixture.txt')
print(json.dumps({'cwd':str(repo),'file':str(file),'baseSha':sha,'fileSha256':hashlib.sha256(raw).hexdigest(),'diffSha256':hashlib.sha256((diff+'\n').encode()).hexdigest()}))
'''


async def remote_fixture(workspace, nonce):
    result = await asyncio.create_subprocess_exec(
        "ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=10", "gpuplct",
        shlex.join(["python3", "-c", REMOTE_GIT_FIXTURE, workspace, nonce]),
        stdout=asyncio.subprocess.PIPE, stderr=asyncio.subprocess.PIPE,
    )
    stdout, stderr = await result.communicate()
    if result.returncode:
        raise RuntimeError("own remote Git fixture failed: " + stderr.decode(errors="replace"))
    return json.loads(stdout)


async def probe(args):
    manifest = json.loads(Path(args.manifest).read_text())
    accepted = json.loads(Path(args.acceptance).read_text())
    if accepted.get("failure") or accepted.get("checks", {}).get("C_A_model_consumed_same_authentic_B_result") is not True:
        raise RuntimeError("use only the fresh healthy genuine acceptance Sessions")
    source_id = accepted["sessions"][args.source]
    target = manifest["nodes"]["gpuplct"]
    if accepted["node_ids"]["gpuplct"] != target["node_id"]:
        raise RuntimeError("acceptance/deployed remote Node identity mismatch")
    token_file = Path(manifest["client_token_file"])
    if token_file.stat().st_mode & 0o077:
        raise RuntimeError("operator token file must be private")
    token = token_file.read_text().strip()
    evidence = {
        "startedAt": datetime.datetime.now(datetime.timezone.utc).isoformat(),
        "kind": "real remote native lifecycle and read-only Git diff",
        "mock": False, "sourceSessionId": source_id, "targetNodeId": target["node_id"],
        "meshBinarySha256": manifest.get("binary_sha256"),
        "nativeBinarySha256": manifest.get("native_codex", {}).get("sha256"),
        "modelTurnsStarted": 0, "actualTuiDiffTest": False,
        "checks": {}, "passed": False,
    }
    client = None
    fork_id = None

    async def rpc(method, params=None):
        return await asyncio.to_thread(router.operator_rpc, manifest, token, method, params or {})

    async def native(method, params):
        return await rpc("mesh.native", {"node_id": target["node_id"], "request": {"method": method, "params": params}})

    def check(name, condition):
        evidence["checks"][name] = bool(condition)
        router.save(Path(args.evidence), evidence)
        if not condition:
            raise AssertionError(name)
        print("PASS " + name, flush=True)

    try:
        source = (await native("thread/read", {"threadId": source_id, "includeTurns": True}))["thread"]
        check("sourceNativeSessionIdleBeforeFork", source["status"]["type"] in ("idle", "notLoaded"))
        source_resume = await native("thread/resume", {"threadId": source_id})
        baseline_hash = history_hash(source)
        baseline_safety = safety(source_resume)
        source_model = source_resume.get("model")
        source_effort = source_resume.get("reasoningEffort", source_resume.get("effort"))
        evidence["sourceHistorySha256"] = baseline_hash
        evidence["sourceSafetyPolicy"] = baseline_safety
        forked = await native("thread/fork", {"threadId": source_id, "ephemeral": False})
        fork_id = forked["thread"]["id"]
        evidence["forkSessionId"] = fork_id
        check("nativeForkHasDistinctRealSessionIdentity", fork_id != source_id and str(uuid.UUID(fork_id)) == fork_id)
        child = (await native("thread/read", {"threadId": fork_id, "includeTurns": True}))["thread"]
        check("nativeForkInheritsOriginalHistoryAndDestinationCwd", history_hash(child) == baseline_hash and child["cwd"] == source["cwd"])
        prejoin = (await rpc("mesh.list_agents"))["agents"]
        check("HTTPForkRemainsUnadvertisedUntilExplicitJoin", not any(agent["session_id"] == fork_id for agent in prejoin))
        name = "Mesh native lifecycle fork " + uuid.uuid4().hex[:12]
        await native("thread/name/set", {"threadId": fork_id, "name": name})
        await rpc("mesh.join_agent", {"node_id": target["node_id"], "session_id": fork_id})
        joined = await rpc("mesh.get_agent", {"session_id": fork_id})
        check("forkExplicitJoinPreservesNodeNameAndCwd", joined["node_id"] == target["node_id"] and joined["name"] == name and joined["cwd"] == source["cwd"])
        models = await native("model/list", {"includeHidden": False})
        candidates = [model for model in models["data"] if model.get("model") != source_model and any(effort.get("reasoningEffort") == "low" for effort in model.get("supportedReasoningEfforts", []))]
        check("destinationNativeModelCatalogProvidesAnotherSupportedModel", bool(candidates))
        selected_model = candidates[0]["model"]
        evidence["forkSelectedModel"] = selected_model
        await native("thread/settings/update", {
            "threadId": fork_id, "model": selected_model, "effort": "low",
            "approvalPolicy": "on-request", "approvalsReviewer": "user",
            "sandboxPolicy": {"type": "readOnly", "networkAccess": False},
        })
        settings = await native("thread/resume", {"threadId": fork_id})
        check("nativeModelAndReasoningSelectionTakesEffectOnFork", settings["model"] == selected_model and settings.get("reasoningEffort", settings.get("effort")) == "low")
        check("forkSafetySettingsRemainReadOnlyAndHumanApproval", settings["approvalPolicy"] == "on-request" and settings.get("approvalsReviewer") == "user" and settings["sandbox"]["type"] == "readOnly" and settings["sandbox"].get("networkAccess") is False)
        rejected = False
        try:
            await native("thread/settings/update", {"threadId": fork_id, "sandboxPolicy": {"type": "dangerFullAccess"}})
        except RuntimeError as exc:
            rejected = "unrestricted" in str(exc)
        check("nativePermissionEscalationRejectedBeforeSettingsChange", rejected)
        unchanged_source = await native("thread/resume", {"threadId": source_id})
        check("forkSettingsDoNotAlterOriginalModelOrPermissions", unchanged_source.get("model") == source_model and unchanged_source.get("reasoningEffort", unchanged_source.get("effort")) == source_effort and safety(unchanged_source) == baseline_safety)

        nonce = uuid.uuid4().hex[:12]
        fixture = await remote_fixture(target["workspace"], nonce)
        evidence["remoteGitFixture"] = fixture
        await native("thread/settings/update", {"threadId": fork_id, "cwd": fixture["cwd"]})
        fixture_settings = await native("thread/resume", {"threadId": fork_id})
        check("forkCwdSettingsRouteToAuthorizedRemoteGitFixture", fixture_settings["thread"]["cwd"] == fixture["cwd"])
        diff = await native("gitDiffToRemote", {"cwd": fixture["cwd"]})
        check("nativeGitDiffUsesRemoteAuthorizedFixture", diff["sha"] == fixture["baseSha"] and "-before-" + nonce in diff["diff"] and "+after-" + nonce in diff["diff"] and "fixture.txt" in diff["diff"])
        evidence["nativeDiffSha256"] = hashlib.sha256(diff["diff"].encode()).hexdigest()
        read_file = await native("fs/readFile", {"path": fixture["file"]})
        check("nativeFileReadOccursAtTargetAndMatchesRemoteFile", hashlib.sha256(base64.b64decode(read_file["dataBase64"])).hexdigest() == fixture["fileSha256"])
        denied_diff = False
        try:
            await native("gitDiffToRemote", {"cwd": "/tmp"})
        except RuntimeError as exc:
            denied_diff = "allowlist" in str(exc)
        check("nativeGitDiffRejectsCwdOutsideDestinationAllowlist", denied_diff)

        # Reserve one real frontend controller only for the global archived list.
        client = await router.RouterClient.open(router.websocket_url(manifest, "ascend"), token, 90, fork_id)
        normal = await client.call("thread/list", {"includedThreadIds": [fork_id], "archived": False})
        check("joinedForkAppearsInGlobalNormalNativeList", any(thread["id"] == fork_id for thread in normal["data"]))
        await client.call("thread/archive", {"threadId": fork_id})
        archived = await rpc("mesh.get_agent", {"session_id": fork_id})
        check("nativeArchiveSynchronizesSeparateArchivedMembership", archived["membership_status"] == "archived")
        normal = await client.call("thread/list", {"includedThreadIds": [fork_id], "archived": False})
        archived_list = await client.call("thread/list", {"includedThreadIds": [fork_id], "archived": True})
        check("globalNativeArchiveFilterSeparatesNormalAndArchived", not any(thread["id"] == fork_id for thread in normal["data"]) and any(thread["id"] == fork_id for thread in archived_list["data"]))
        await client.call("thread/unarchive", {"threadId": fork_id})
        unarchived = await rpc("mesh.get_agent", {"session_id": fork_id})
        restored = (await client.call("thread/read", {"threadId": fork_id, "includeTurns": True}))["thread"]
        check("nativeUnarchiveRestoresSameIdNameAndHistory", unarchived["membership_status"] == "joined" and restored["id"] == fork_id and restored["name"] == name and history_hash(restored) == baseline_hash)
        await client.close()
        client = None
        final_source = (await native("thread/read", {"threadId": source_id, "includeTurns": True}))["thread"]
        check("sourceIdNameCwdAndHistoryUnaffectedByForkLifecycle", final_source["id"] == source_id and final_source["name"] == source["name"] and final_source["cwd"] == source["cwd"] and history_hash(final_source) == baseline_hash)

        nodes = await rpc("mesh.list_nodes")
        descriptors = {node["node_name"]: node["capabilities"] for node in nodes}
        evidence["capabilityDescriptorSummary"] = {}
        for node_name in ("ascend", "gpuplct"):
            value = descriptors[node_name]
            check("capabilities_" + node_name + "_realSystemMemorySoftwareModelsAndLimits", value.get("os") == "linux" and value.get("arch") == "x86_64" and value.get("cpus", 0) > 0 and value.get("memory", {}).get("total_bytes", 0) > 0 and value.get("memory", {}).get("available_bytes", 0) > 0 and isinstance(value.get("software"), dict) and bool(value["software"].get("codex")) and isinstance(value.get("available_models"), list) and bool(value["available_models"]) and value.get("project_scope") == "enrolled_session_cwd" and value.get("max_concurrent_turns", 0) > 0 and isinstance(value.get("capability_tags"), list))
            evidence["capabilityDescriptorSummary"][node_name] = {
                "os": value["os"], "arch": value["arch"], "cpus": value["cpus"],
                "memory": value["memory"], "software": value["software"],
                "modelCount": len(value["available_models"]), "capabilityTags": value["capability_tags"],
                "maxConcurrentTurns": value["max_concurrent_turns"], "acceleratorRuntimeStatus": value.get("accelerator_runtime_status"),
            }
        evidence["passed"] = all(evidence["checks"].values())
    except Exception as exc:
        evidence["failure"] = {"type": type(exc).__name__, "message": str(exc)}
    finally:
        if client is not None:
            await client.close()
        evidence["finishedAt"] = datetime.datetime.now(datetime.timezone.utc).isoformat()
        router.save(Path(args.evidence), evidence)
    print(json.dumps(evidence, indent=2, sort_keys=True))
    return 0 if evidence["passed"] else 1


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--manifest", default=str(ROOT / ".mesh/cluster/manifest.json"))
    parser.add_argument("--acceptance", default=str(ROOT / ".mesh/cluster/acceptance-evidence.json"))
    parser.add_argument("--source", choices=("B", "C"), default="B")
    parser.add_argument("--evidence", default=str(ROOT / ".mesh/cluster/native-lifecycle-evidence.json"))
    return asyncio.run(probe(parser.parse_args()))


if __name__ == "__main__":
    sys.exit(main())
