// The Machines tab's open History folds (`specs/zxzg-machine-maintenance` MU22): open with the
// machine rows. Without a provider a fold keeps its own state.
import { createContext } from "react";

export const HistoryFolds = createContext<{ open: ReadonlySet<string>; toggle: (key: string, open: boolean) => void } | null>(null);
