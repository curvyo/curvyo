// The device group's one enrolment for the Connector picks (`specs/yccg-cloud` ux-notes 22.5): the
// Machines tab provides it, a machine's pick opens its form in place.
import { createContext } from "react";

import type { EnrolApi } from "@/hooks/useEnrol";

/** The enrolment of the device group, `null` outside a group on a cloud. */
export const EnrolContext = createContext<EnrolApi | null>(null);
