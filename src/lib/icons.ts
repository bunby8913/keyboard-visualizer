import type { FunctionalComponent } from 'vue'
import type { LucideProps } from '@lucide/vue'
import {
  ArrowDown, ArrowLeft, ArrowRight, ArrowUp, Battery, Bell, Bookmark, Camera, Check,
  ClipboardPaste, Clock, Code, Command, Copy, CornerDownLeft, Delete, Download, Edit3, Eye, File,
  Filter, Folder, GripHorizontal, Grid, Headphones, Heart, Home, Image, Keyboard, Layers,
  LayoutGrid, Lock, LockOpen, Mail, Maximize2, MessageSquare, Mic, Monitor, Moon, MousePointer2,
  Move, Music, Navigation, Play, Plus, Printer, Redo2, RefreshCw, RotateCcw, RotateCw, Save, Scissors,
  Search, Settings, SkipBack, SkipForward, SlidersHorizontal, Smartphone, Square, Star, Sun, SunDim,
  Tag, Terminal, TextCursorInput, Trash2, Undo2, Upload, User, Volume1, Volume2, VolumeX,
  Wifi, X, Zap,
} from '@lucide/vue'

type IconComponent = FunctionalComponent<LucideProps>

const ICONS: Record<string, IconComponent> = {
  'arrow-down': ArrowDown,
  'arrow-left': ArrowLeft,
  'arrow-right': ArrowRight,
  'arrow-up': ArrowUp,
  battery: Battery,
  bell: Bell,
  bookmark: Bookmark,
  camera: Camera,
  check: Check,
  'clipboard-paste': ClipboardPaste,
  clock: Clock,
  code: Code,
  command: Command,
  copy: Copy,
  'corner-down-left': CornerDownLeft,
  delete: Delete,
  download: Download,
  'edit-3': Edit3,
  eye: Eye,
  file: File,
  filter: Filter,
  folder: Folder,
  grip: GripHorizontal,
  grid: Grid,
  headphone: Headphones,
  heart: Heart,
  home: Home,
  image: Image,
  keyboard: Keyboard,
  layers: Layers,
  'layout-grid': LayoutGrid,
  lock: Lock,
  'lock-open': LockOpen,
  mail: Mail,
  'maximize-2': Maximize2,
  'message-square': MessageSquare,
  mic: Mic,
  monitor: Monitor,
  moon: Moon,
  'mouse-pointer-2': MousePointer2,
  move: Move,
  music: Music,
  navigation: Navigation,
  play: Play,
  plus: Plus,
  printer: Printer,
  'redo-2': Redo2,
  'refresh-cw': RefreshCw,
  'rotate-ccw': RotateCcw,
  'rotate-cw': RotateCw,
  save: Save,
  scissors: Scissors,
  search: Search,
  settings: Settings,
  'skip-back': SkipBack,
  'skip-forward': SkipForward,
  'sliders-horizontal': SlidersHorizontal,
  smartphone: Smartphone,
  square: Square,
  star: Star,
  sun: Sun,
  'sun-dim': SunDim,
  tag: Tag,
  terminal: Terminal,
  'text-cursor-input': TextCursorInput,
  'trash-2': Trash2,
  'undo-2': Undo2,
  upload: Upload,
  user: User,
  'volume-1': Volume1,
  'volume-2': Volume2,
  'volume-x': VolumeX,
  wifi: Wifi,
  x: X,
  zap: Zap,
}

export const ICON_NAMES: string[] = Object.keys(ICONS)

export function resolveIcon(name: string | null): IconComponent | null {
  if (!name) return null
  return ICONS[name] ?? null
}

/*
 * Auto icons that do not identify the key on their own.
 * The mouse pointer is used for every mouse move and button key, so the
 * direction and button stay hidden. The layers stack is used for every
 * layer op and target, so MO(1) and TO(2) keys would look the same.
 * Compact keys show a short text label instead for these icons.
 * A custom icon from the profile always wins over this list.
 */
const AMBIGUOUS_AUTO_ICONS = new Set(['mouse-pointer-2', 'layers'])

export function isAmbiguousAutoIcon(name: string | null): boolean {
  return name !== null && AMBIGUOUS_AUTO_ICONS.has(name)
}

export function resolveCompactIcon(name: string | null, custom = false): IconComponent | null {
  const icon = resolveIcon(name)
  if (!icon) return null
  if (!custom && isAmbiguousAutoIcon(name)) return null
  return icon
}
