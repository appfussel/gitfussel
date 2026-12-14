import {
  ArrowDown,
  ArrowDownLeft,
  ArrowDownToLine,
  ArrowLeft,
  ArrowRight,
  ArrowUp,
  ArrowUpDown,
  ArrowUpRight,
  BookOpen,
  Broom,
  Check,
  Cherry,
  ChevronDown as LucideChevronDown,
  ChevronLeft as LucideChevronLeft,
  ChevronRight as LucideChevronRight,
  ChevronsDownUp,
  ChevronsUpDown,
  Cloud,
  Columns2,
  Combine,
  Copy,
  Eye,
  EyeOff,
  Bandage,
  Boxes,
  Bug,
  CircleCheck,
  CircleX,
  FileBox,
  HardDriveDownload,
  SkipForward,
  FilePen,
  FolderSearch,
  FileDiff,
  FileInput,
  FilePlus2,
  Folder,
  FolderOpen,
  FolderTree,
  GitBranch,
  GitBranchPlus,
  GitCommitHorizontal,
  GitCompare,
  GitGraph,
  GitMerge,
  GitPullRequestArrow,
  History,
  House,
  Keyboard,
  ListOrdered,
  ListRestart,
  Lock,
  Minus,
  Package,
  PackageCheck,
  PackageOpen,
  PackagePlus,
  Palette,
  PanelLeftRightDashed,
  PanelsTopLeft,
  Pencil,
  Plus,
  RefreshCw,
  RotateCcw,
  Search,
  Settings,
  ShieldCheck,
  Square,
  SquareArrowOutUpRight,
  SquareTerminal,
  Star,
  Tag,
  TextAlignJustify,
  Trash2,
  TriangleAlert,
  Undo,
  Undo2,
  UserRound,
  WandSparkles,
  Wrench,
  X,
  type LucideIcon,
} from "@lucide/svelte";

export type IconType = LucideIcon;

export const PlusIcon = Plus;
export const MinusIcon = Minus;
export const FolderIcon = Folder;
export const BranchIcon = GitBranch;
export const NewBranchIcon = GitBranchPlus;
export const HomeIcon = House;
export const ChevronDown = LucideChevronDown;
export const ChevronRight = LucideChevronRight;
export const ChevronLeft = LucideChevronLeft;
export const SearchIcon = Search;
export const TagIcon = Tag;
export const StarIcon = Star;
export const WorktreeIcon = FolderTree;
export const SubmoduleIcon = Boxes;
export const OpenFolderIcon = FolderOpen;
/** Open something in a new tab. */
export const OpenTabIcon = SquareArrowOutUpRight;
export const LockIcon = Lock;
export const RemoteIcon = Cloud;
export const ConsoleIcon = SquareTerminal;
export const TrustIcon = ShieldCheck;
export const WarnIcon = TriangleAlert;
export const ThemeIcon = Palette;
export const KeyboardIcon = Keyboard;
export const ArrowUpIcon = ArrowUp;
export const ArrowDownIcon = ArrowDown;
export const ArrowLeftIcon = ArrowLeft;
export const ArrowRightIcon = ArrowRight;
/** Chevrons pointing at each other: fold away, collapse all. */
export const FoldIcon = ChevronsDownUp;
/** Chevrons pointing apart: expand all. */
export const ExpandAllIcon = ChevronsUpDown;
export const RefreshIcon = RefreshCw;
export const RollbackIcon = Undo2;
export const DiffIcon = FileDiff;
export const StashIcon = PackagePlus;
/** The stash list, as opposed to stashing. */
export const StashesIcon = Package;
/** Apply a stash and keep it. */
export const ApplyStashIcon = PackageCheck;
/** Apply a stash and drop it. */
export const PopStashIcon = PackageOpen;
export const PatchIcon = FilePlus2;
export const ApplyPatchIcon = FileInput;
export const EyeIcon = Eye;
export const IgnoreIcon = EyeOff;
export const OpenEditorIcon = FilePen;
export const RevealIcon = FolderSearch;
export const CheckIcon = Check;
export const GearIcon = Settings;
export const TabsIcon = PanelsTopLeft;
export const UserIcon = UserRound;
export const MaintenanceIcon = Wrench;
export const CleanUpIcon = Broom;
export const SplitViewIcon = Columns2;
export const UnifiedViewIcon = TextAlignJustify;
export const SliderViewIcon = PanelLeftRightDashed;
export const PreviewIcon = BookOpen;
export const TrashIcon = Trash2;
export const FetchIcon = ArrowDownToLine;
/** Arrow down-left: pull, update a branch from its upstream. */
export const UpdateIcon = ArrowDownLeft;
export const PullIcon = UpdateIcon;
/** Arrow up-right: push. */
export const PushIcon = ArrowUpRight;
export const LogIcon = GitGraph;
export const CommitIcon = GitCommitHorizontal;
export const MergeIcon = GitMerge;
export const RebaseIcon = GitPullRequestArrow;
export const InteractiveRebaseIcon = ListOrdered;
/** Several commits pressed into one. */
export const SquashIcon = Combine;
export const FixupIcon = Bandage;
export const BisectIcon = Bug;
export const GoodIcon = CircleCheck;
export const BadIcon = CircleX;
export const SkipIcon = SkipForward;
export const LfsIcon = FileBox;
export const DownloadIcon = HardDriveDownload;
export const CherryPickIcon = Cherry;
export const RevertIcon = RotateCcw;
export const ResetIcon = ListRestart;
export const UndoIcon = Undo;
export const EditIcon = Pencil;
export const CopyIcon = Copy;
export const MaximizeIcon = Square;
/** Arrows up and down: graph and sort options. */
export const SortIcon = ArrowUpDown;
export const HistoryIcon = History;
export const CloseIcon = X;
export const CompareIcon = GitCompare;
export const WandIcon = WandSparkles;

/** Icons drawn smaller than 16px unless a size is given. */
export const defaultSizes = new Map<IconType, number>([[ChevronDown, 12], [ChevronRight, 12], [ChevronLeft, 12], [CheckIcon, 14], [CloseIcon, 10]]);
