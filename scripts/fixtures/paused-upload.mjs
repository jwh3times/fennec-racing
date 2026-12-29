// Run by the isolation test in a child process. Pause with a partial release on disk.
import { overlays as target } from "../rehearsal.mjs";
export { insights } from "../rehearsal.mjs";

export const overlays = {
  ...target,
  async upload(release, name, body) {
    await target.upload(release, name, body);
    if (name !== "CHANGELOG.md") {
      process.send({ tag: release.tag, name });
      // The test stops this publisher while another merge is waiting.
      await new Promise(resolve => process.once("message", resolve));
    }
  },
};
