// Forget pairing: the stored pairing with a connector goes, for every profile on it (`specs/0177`
// criterion 40).
import { connectorHost, linkStore } from "@/hooks/useLinkEntry";

/** Forgets what `profileId` is paired with; `all` are the profiles that shared the pairing. */
export async function forgetPairing(profileId: string, all: readonly string[]): Promise<void> {
  await connectorHost.invoke("connector_forget", { profileId });
  for (const id of all) {
    linkStore.patch(id, { link: "not_paired", paired: null, status: null, held: null, pageJobId: null, keyChanged: null, lost: false });
  }
}
