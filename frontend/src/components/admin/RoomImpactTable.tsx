// The rooms of one account, as Disable and Delete warn with them (`specs/yccg-cloud/ux-notes.md`
// 15.8, criterion 34): a table named "Rooms of marc", the 10 largest, then one row for the rest.
// It names no workspace or device; a connector's room has a Connector cell (online since, or
// offline: criterion 87, ux-notes 23.1), shown only when such a room is listed.

import { FRAME, MONO, NUM, TABLE, TD, TH } from "@/components/admin/adminUi";
import type { Room } from "@/lib/cloudAdmin";
import { adminTexts } from "@/lib/cloudAdminText";
import { capRooms } from "@/lib/cloudAdminView";
import {
  cloud_admin_also_used_by,
  cloud_admin_bytes_text,
  cloud_admin_connector_seen,
  cloud_admin_iso_day,
  cloud_admin_more_rooms,
  cloud_admin_rooms_caption,
  cloud_admin_room_short,
} from "@/wasm-bindings/curvyo_editor_wasm.js";

export function RoomImpactTable({ name, rooms }: { name: string; rooms: readonly Room[] }) {
  const text = adminTexts();
  const { shown, more } = capRooms(rooms);
  const connectors = shown.some((room) => room.connector !== undefined);
  if (shown.length === 0) {
    return null;
  }
  return (
    <div className={FRAME}>
      <table className={TABLE}>
        <caption className="px-2 py-1 text-left text-xs text-[var(--panel-muted-fg)]">{cloud_admin_rooms_caption(name)}</caption>
        <thead>
          <tr>
            <th scope="col" className={TH}>
              {text.room}
            </th>
            <th scope="col" className={`${TH} ${NUM}`}>
              {text.size}
            </th>
            <th scope="col" className={TH}>
              {text.lastWrite}
            </th>
            <th scope="col" className={`${TH} ${NUM}`}>
              {text.members}
            </th>
            <th scope="col" className={`${TH} ${NUM}`}>
              {text.online}
            </th>
            <th scope="col" className={TH}>
              {text.alsoUsedBy}
            </th>
            {connectors ? (
              <th scope="col" className={TH}>
                {text.connector}
              </th>
            ) : null}
          </tr>
        </thead>
        <tbody>
          {shown.map((room) => (
            <tr key={room.id}>
              <td className={`${TD} ${MONO}`}>
                {cloud_admin_room_short(room.id)}
              </td>
              <td className={`${TD} ${NUM}`}>{cloud_admin_bytes_text(room.bytes)}</td>
              <td className={TD}>{room.lastWrite === "" ? text.dash : cloud_admin_iso_day(room.lastWrite)}</td>
              <td className={`${TD} ${NUM}`}>{room.members}</td>
              <td className={`${TD} ${NUM}`}>{room.online}</td>
              <td className={TD} dir="auto">
                {cloud_admin_also_used_by(JSON.stringify(room.alsoUsedBy), room.withoutAccount)}
              </td>
              {connectors ? (
                <td className={TD}>
                  {room.connector === undefined ? "" : cloud_admin_connector_seen(room.connector === "offline" ? -1 : room.connector)}
                </td>
              ) : null}
            </tr>
          ))}
          {more === null ? null : (
            <tr>
              <td className={TD} colSpan={connectors ? 7 : 6}>
                {cloud_admin_more_rooms(more.count, more.bytes)}
              </td>
            </tr>
          )}
        </tbody>
      </table>
    </div>
  );
}
