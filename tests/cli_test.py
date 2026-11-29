"""CLI lifecycle, persistent settings, and safe zsh setup, using disposable homes."""
import json
import os
from pathlib import Path
import select
import signal
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parents[1]
CLI = ROOT / "target/debug/figfig"


class CliIntegration(unittest.TestCase):
    def setUp(self):
        self.assertTrue(CLI.exists(), "Build first: cargo build -p figfig-cli")
        self.temp = tempfile.TemporaryDirectory(prefix="figfig-cli-", dir="/private/tmp")
        self.addCleanup(self.temp.cleanup)
        self.directory = Path(self.temp.name)
        self.runtime = self.directory / "runtime"
        self.config = self.directory / "config"
        self.app = self.directory / "fixture.app"
        executable = self.app / "Contents/MacOS/figfig-desktop"
        executable.parent.mkdir(parents=True)
        executable.write_text(f"#!{sys.executable}\nimport sys\nsys.path.insert(0, {str(ROOT / 'tests')!r})\nfrom helpers import run_helper\nrun_helper(*sys.argv[1:])\n")
        executable.chmod(0o755)
        self.env = {**os.environ, "HOME": str(self.directory), "ZDOTDIR": str(self.directory), "FIGFIG_RUNTIME_DIR": str(self.runtime), "FIGFIG_CONFIG_DIR": str(self.config), "FIGFIG_APP": str(self.app), "FIGFIG_TERMINAL_PID": "0"}
        self.addCleanup(self.stop_helper)

    def call(self, *args, ok=True):
        result = subprocess.run([str(CLI), *args], env=self.env, text=True, capture_output=True, timeout=10)
        if ok:
            self.assertEqual(result.returncode, 0, result.stderr)
        else:
            self.assertNotEqual(result.returncode, 0, result.stdout)
        return result

    def stop_helper(self):
        if (self.runtime / "app.sock").exists():
            subprocess.run([str(CLI), "stop"], env=self.env, capture_output=True, timeout=5)
        pid = self.runtime / "fixture.pid"
        if pid.exists():
            try:
                os.kill(int(pid.read_text()), signal.SIGTERM)
            except (OSError, ValueError):
                pass

    def test_setup_preserves_existing_configuration_and_is_idempotent(self):
        rc = self.directory / ".zshrc"
        original = "# user settings\nexport USER_SETTING=preserved"
        rc.write_text(original)
        self.call("setup")
        content = rc.read_text()
        self.assertTrue(content.startswith(original + "\n"))
        self.assertIn("figfig init zsh", content)
        self.assertEqual((self.directory / ".zshrc.figfig-backup").read_text(), original)
        self.call("setup")
        self.assertEqual(rc.read_text(), content)
        self.assertFalse((self.runtime / "app.sock").exists())

    @unittest.skipUnless(sys.platform == "darwin", "macOS cursor bundle")
    def test_shared_tracker_setup_aliases_and_removal_use_one_bundle(self):
        bundle = self.directory / "Library/Input Methods/figfig Cursor.app"
        self.call("setup", "terminal")
        self.assertTrue((bundle / "Contents/MacOS/figfig-cursor").is_file())
        before = (bundle / "Contents/Info.plist").read_bytes()
        self.call("setup", "zed")
        self.assertEqual((bundle / "Contents/Info.plist").read_bytes(), before)
        self.assertIn("dev.figfig.cursor", before.decode())
        self.call("setup", "terminal", "unexpected", ok=False)
        self.assertTrue(bundle.is_dir())
        self.call("setup", "zed", "--remove")
        self.assertFalse(bundle.exists())
        self.call("setup", "terminal", "--remove")
        self.assertFalse(bundle.exists())

    def test_settings_can_be_changed_without_starting_a_helper(self):
        self.call("config", "set", "popup", "false")
        self.call("config", "set", "max-candidates", "6")
        self.assertEqual(self.call("config", "get", "popup").stdout.strip(), "false")
        settings = json.loads(self.call("config").stdout)
        self.assertEqual(settings, {"popupEnabled": False, "historyEnabled": True, "maxCandidates": 6})
        self.assertEqual(self.call("settings").stdout, self.call("config").stdout)
        self.assertFalse((self.runtime / "app.sock").exists())

    def test_doctor_explains_electron_positioning_and_missing_permissions(self):
        self.env.update(FIGFIG_FIXTURE_TERMINAL="VSCode", FIGFIG_FIXTURE_ACCESSIBILITY="0")
        self.call("start")
        result = self.call("doctor", ok=False)
        self.assertIn("Focused terminal: VSCode", result.stdout)
        self.assertIn("Accessibility; optional InputMethodKit fallback", result.stdout)
        self.assertIn("figfig permissions", result.stderr)

    def test_doctor_reports_unconfigured_optional_cursor_tracker(self):
        self.env.update(
            FIGFIG_FIXTURE_TERMINAL="Cursor",
            FIGFIG_FIXTURE_CURSOR_TRACKER_ERROR="Cursor Tracking is not registered. Run `figfig setup terminal`.",
        )
        self.call("start")
        result = self.call("doctor")
        self.assertIn("Accessibility: true", result.stdout)
        self.assertIn("Optional InputMethodKit fallback", result.stdout)
        self.assertIn("Cursor Tracking is not registered", result.stdout)

    def test_doctor_reports_legacy_disabled_tracker_as_optional_in_cursor(self):
        self.env.update(
            FIGFIG_FIXTURE_TERMINAL="Cursor",
            FIGFIG_FIXTURE_POSITION_ERROR="Cursor Tracking is registered but disabled by macOS. Log out of macOS and back in.",
        )
        self.call("start")
        result = self.call("doctor")
        self.assertIn(
            "Optional InputMethodKit fallback (if you choose to enable it): Cursor Tracking is registered but disabled",
            result.stdout,
        )

    def test_doctor_requires_accessibility_for_terminal_app(self):
        self.env.update(FIGFIG_FIXTURE_TERMINAL="Terminal.app", FIGFIG_FIXTURE_ACCESSIBILITY="0")
        self.call("start")
        result = self.call("doctor", ok=False)
        self.assertIn("Accessibility: false", result.stdout)
        self.assertIn("figfig permissions", result.stderr)

    def test_doctor_explains_jetbrains_plugin_without_requiring_accessibility(self):
        self.env.update(FIGFIG_FIXTURE_TERMINAL="IntelliJ IDEA", FIGFIG_FIXTURE_ACCESSIBILITY="0")
        self.call("start")
        result = self.call("doctor")
        self.assertIn("figfig Terminal plugin (JetBrains)", result.stdout)

    def test_doctor_requires_the_jetbrains_plugin(self):
        self.env.update(
            FIGFIG_FIXTURE_TERMINAL="IntelliJ IDEA",
            FIGFIG_FIXTURE_ACCESSIBILITY="0",
            FIGFIG_FIXTURE_POSITION_ERROR="Install the figfig Terminal plugin.",
        )
        self.call("start")
        result = self.call("doctor", ok=False)
        self.assertIn("Install the figfig Terminal plugin.", result.stdout)
        self.assertIn("Cursor positioning is unavailable", result.stderr)

    def test_doctor_fails_when_zed_cursor_tracking_is_disabled(self):
        self.env.update(
            FIGFIG_FIXTURE_TERMINAL="Zed",
            FIGFIG_FIXTURE_POSITION_ERROR="Cursor Tracking is registered but disabled by macOS. Log out of macOS and back in, then run `figfig setup terminal` again.",
        )
        self.call("start")
        result = self.call("doctor", ok=False)
        self.assertIn("Focused terminal: Zed", result.stdout)
        self.assertIn("registered but disabled", result.stdout)
        self.assertIn("Log out of macOS", result.stdout)
        self.assertIn("Cursor positioning is unavailable", result.stderr)

    def test_doctor_reports_the_available_zed_window_popup(self):
        self.env.update(FIGFIG_FIXTURE_TERMINAL="Zed", FIGFIG_FIXTURE_ZED_WINDOW_POPUP="1")
        self.call("start")
        result = self.call("doctor")
        self.assertIn("Popup positioning: Zed window (cursor tracking unavailable)", result.stdout)

    def test_invalid_settings_do_not_overwrite_saved_values(self):
        self.call("config", "set", "history", "false")
        before = (self.config / "settings.json").read_bytes()
        for key, value in [("max-candidates", "2"), ("max-candidates", "13"), ("popup", "yes"), ("unknown", "true")]:
            with self.subTest(key=key, value=value):
                self.call("config", "set", key, value, ok=False)
                self.assertEqual((self.config / "settings.json").read_bytes(), before)

    def test_start_pause_resume_config_and_stop_are_controlled_from_cli(self):
        self.call("start")
        self.assertTrue((self.runtime / "app.sock").exists())
        self.call("start")
        self.call("pause")
        self.assertIn("Paused: true", self.call("doctor").stdout)
        self.call("resume")
        self.assertIn("Paused: false", self.call("doctor").stdout)
        self.call("config", "set", "history", "false")
        pid_file = self.runtime / "fixture.pid"
        pid = pid_file.read_text()
        self.assertIn("already granted", self.call("permissions").stdout)
        self.assertEqual(pid_file.read_text(), pid)
        self.assertFalse((self.runtime / "accessibility-probed").exists())
        self.call("stop")

    def test_permissions_help_has_no_side_effects(self):
        for flag in ("--help", "-h"):
            with self.subTest(flag=flag):
                self.assertIn("Usage: figfig permissions", self.call("permissions", flag).stdout)
        self.assertIn("Usage: figfig permissions", self.call("permissions", "extra", ok=False).stderr)
        self.assertFalse(self.runtime.exists())

    def grant_accessibility_while_permissions_waits(self):
        with subprocess.Popen(
            [str(CLI), "permissions"], env=self.env,
            stdout=subprocess.PIPE, stderr=subprocess.PIPE, text=True,
        ) as process:
            try:
                deadline = time.monotonic() + 4
                probe = self.runtime / "accessibility-probed"
                while not probe.exists() and process.poll() is None and time.monotonic() < deadline:
                    time.sleep(0.02)
                self.assertTrue(probe.exists(), "permissions did not run a fresh probe")
                self.assertIn("Accessibility: false", self.call("doctor", ok=False).stdout)
                (self.runtime / "accessibility-granted").touch()
                stdout, stderr = process.communicate(timeout=8)
                return subprocess.CompletedProcess(process.args, process.returncode, stdout, stderr)
            finally:
                if process.poll() is None:
                    process.kill()

    def test_permissions_waits_for_grant_and_restarts_stale_helper(self):
        self.env.update(
            FIGFIG_FIXTURE_TERMINAL="Cursor",
            FIGFIG_FIXTURE_ACCESSIBILITY="0",
            FIGFIG_FIXTURE_ACCESSIBILITY_AFTER_RESTART="1",
        )
        self.call("start")
        pid_file = self.runtime / "fixture.pid"
        old_pid = pid_file.read_text()

        result = self.grant_accessibility_while_permissions_waits()

        self.assertEqual(result.returncode, 0, result.stderr)
        self.assertIn(str(self.app.resolve()), result.stdout)
        self.assertIn("Accessibility permission is granted", result.stdout)
        self.assertNotEqual(pid_file.read_text(), old_pid)
        self.assertIn("Accessibility: true", self.call("doctor").stdout)

    def test_permissions_fails_if_restarted_helper_still_lacks_access(self):
        self.env.update(FIGFIG_FIXTURE_ACCESSIBILITY="0")
        self.call("start")
        pid_file = self.runtime / "fixture.pid"
        old_pid = pid_file.read_text()

        result = self.grant_accessibility_while_permissions_waits()

        self.assertEqual(result.returncode, 1)
        self.assertIn("still unavailable after restarting", result.stderr)
        self.assertIn("figfig doctor", result.stderr)
        self.assertNotEqual(pid_file.read_text(), old_pid)

    def test_bridge_automatically_starts_the_background_helper(self):
        process = subprocess.Popen([str(CLI), "bridge", "auto-start"], env=self.env, stdin=subprocess.PIPE, stdout=subprocess.PIPE, stderr=subprocess.PIPE)
        try:
            ready, _, _ = select.select([process.stdout], [], [], 8)
            self.assertTrue(ready, "Bridge did not start its helper")
            self.assertEqual(process.stdout.readline(), b"P 1 1\n")
            self.assertTrue((self.runtime / "app.sock").exists())
        finally:
            process.kill()
            process.wait(timeout=3)
            for pipe in [process.stdin, process.stdout, process.stderr]:
                pipe.close()
