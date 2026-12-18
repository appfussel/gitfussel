<script lang="ts">
  import { openUrl } from "@tauri-apps/plugin-opener";
  import AboutView, { type LicensedPackage } from "uifussel/components/AboutView.svelte";
  import licenseText from "../../LICENSE?raw";
  import logo from "../../src-tauri/icons/icon.svg";
  import { api, errorMessage } from "../lib/api";
  import { REPO } from "../lib/updates";
  import packages from "../licenses.json";

  let git = $state("");
  api.gitVersion().then(
    (v) => (git = v),
    (e) => (git = errorMessage(e)),
  );
</script>

<AboutView
  name="gitfussel"
  {logo}
  description="A fusselige git client."
  license="AGPL-3.0-or-later"
  {licenseText}
  links={[
    { label: "Source code", url: REPO },
    { label: "Releases", url: `${REPO}/releases` },
    { label: "Report a bug", url: `${REPO}/issues` },
  ]}
  credits={[
    {
      name: "OpenIDEA",
      text: "The Git backend (ide-core, ide-vcs), vendored and changed a little; see UPSTREAM.md and NOTICE",
      license: "Apache-2.0",
      url: "https://github.com/l0ng-ai/openidea",
    },
  ]}
  packages={packages as LicensedPackage[]}
  onOpen={openUrl}
>
  {#snippet versions()}
    <div class="settings-item">
      <div class="settings-label"><span>Git</span></div>
      <div class="settings-control end"><code>{git}</code></div>
    </div>
  {/snippet}
</AboutView>
