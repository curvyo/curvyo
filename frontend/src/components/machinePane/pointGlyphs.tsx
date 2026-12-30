// The glyphs of the points list's rows and actions (`specs/3q0n-machine-setup-and-jog` slice 4c, UX 7.5).
import { Anchor, ArrowDownToLine, CircleDashed, Eraser, Eye, EyeOff, LocateFixed, MapPin, Navigation, Trash2 } from "lucide-react";

export const LEADS = { stored: <Anchor size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />, temp: <CircleDashed size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />, own: <MapPin size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden /> };
export const GLYPHS = {
  go: <Navigation size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  lower: <ArrowDownToLine size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  set: <LocateFixed size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  clear: <Eraser size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  eye: <Eye size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  eyeOff: <EyeOff size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
  trash: <Trash2 size={16} strokeWidth={1.5} absoluteStrokeWidth aria-hidden />,
};
