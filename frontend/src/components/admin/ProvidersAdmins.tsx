// The Providers and admins section (`specs/yccg-cloud/ux-notes.md` 15.10, criterion 22): what the
// configuration file on the server says, as plain tables. No control, no edit look: nothing here
// can be changed from the page.

import { FRAME, HEADING, MONO, SECTION, TABLE, TD, TH } from "@/components/admin/adminUi";
import { Tooltip } from "@/components/ui/tooltip";
import type { Overview } from "@/lib/cloudAdmin";
import { adminTexts } from "@/lib/cloudAdminText";
import {
  cloud_admin_filters_text,
  cloud_admin_group,
  cloud_admin_middle_cut,
  cloud_admin_subject,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

/** The most characters of an issuer address the table shows; the whole text is the title. */
const ISSUER_MAX = 40;

export function ProvidersAdmins({ overview }: { overview: Overview | null }) {
  const text = adminTexts();
  return (
    <section aria-labelledby="admin-providers" className={SECTION}>
      <Tooltip side="bottom" content={text.providersTooltip}>
        <h2 id="admin-providers" tabIndex={-1} aria-description={text.providersTooltip} className={`${HEADING} w-fit`}>
          {text.providersAndAdmins}
        </h2>
      </Tooltip>
      {overview === null ? null : (
        <>
          <div className={FRAME}>
            <table className={TABLE}>
              <caption className="sr-only">{text.providers}</caption>
              <thead>
                <tr>
                  <th scope="col" className={TH}>
                    {text.name}
                  </th>
                  <th scope="col" className={TH}>
                    {text.id}
                  </th>
                  <th scope="col" className={TH}>
                    {text.issuer}
                  </th>
                  <th scope="col" className={TH}>
                    {text.filters}
                  </th>
                  <th scope="col" className={TH}>
                    {text.state}
                  </th>
                </tr>
              </thead>
              <tbody>
                {overview.providers.map((provider) => (
                  <tr key={provider.id}>
                    <td className={TD}>{provider.name}</td>
                    <td className={`${TD} ${MONO}`}>{provider.id}</td>
                    <td className={TD}>
                      <Tooltip side="bottom" content={provider.issuer}>
                        <span className={MONO}>{cloud_admin_middle_cut(provider.issuer, ISSUER_MAX)}</span>
                      </Tooltip>
                    </td>
                    <td className={TD}>{cloud_admin_filters_text(provider.emailDomain, provider.group)}</td>
                    <td className={TD}>{provider.ready ? text.ready : text.cannotBeReached}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
          <div className={FRAME}>
            <table className={TABLE}>
              <caption className="sr-only">{text.admins}</caption>
              <thead>
                <tr>
                  <th scope="col" className={TH}>
                    {text.provider}
                  </th>
                  <th scope="col" className={TH}>
                    {text.named}
                  </th>
                </tr>
              </thead>
              <tbody>
                {overview.admins.map((admin) => (
                  <tr key={`${admin.provider}:${admin.subject}:${admin.group}`}>
                    <td className={TD}>{overview.providers.find((p) => p.id === admin.provider)?.name ?? admin.provider}</td>
                    <td className={`${TD} ${MONO}`}>{admin.group === "" ? cloud_admin_subject(admin.subject) : cloud_admin_group(admin.group)}</td>
                  </tr>
                ))}
              </tbody>
            </table>
          </div>
        </>
      )}
    </section>
  );
}
