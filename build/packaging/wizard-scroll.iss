type
  TBarInfo = record
    Size, Mask: Cardinal;
    Min, Max: Integer;
    Page: Cardinal;
    Pos, Track: Integer;
  end;
  TBarPoint = record X, Y: Integer; end;
  TBarRect = record Left, Top, Right, Bottom: Integer; end;

function WorkArea(Action, Param: Cardinal; var R: TBarRect; Flags: Cardinal): Boolean;
  external 'SystemParametersInfoW@user32.dll stdcall';
function BarTimer(W: HWND; ID: UINT_PTR; Interval: UINT; Proc: NativeInt): UINT_PTR;
  external 'SetTimer@user32.dll stdcall';
function StopTimer(W: HWND; ID: UINT_PTR): BOOL;
  external 'KillTimer@user32.dll stdcall';
function ReadScroll(W: HWND; Bar: Integer; var Info: TBarInfo): BOOL;
  external 'GetScrollInfo@user32.dll stdcall';
function ReadClient(W: HWND; var R: TBarRect): BOOL;
  external 'GetClientRect@user32.dll stdcall';
function CursorPosition(var P: TBarPoint): BOOL;
  external 'GetCursorPos@user32.dll stdcall';
function ToClient(W: HWND; var P: TBarPoint): BOOL;
  external 'ScreenToClient@user32.dll stdcall';
function KeyState(Key: Integer): SmallInt;
  external 'GetAsyncKeyState@user32.dll stdcall';
function Foreground: HWND;
  external 'GetForegroundWindow@user32.dll stdcall';
function MakeThumb(ExStyle: Cardinal; ClassName, Title: String; Style: Cardinal;
  X,Y,W,H: Integer; Parent, Menu, Instance: HWND; Param: NativeInt): HWND;
  external 'CreateWindowExW@user32.dll stdcall';
function MoveThumb(W: HWND; X,Y,Width,Height: Integer; Repaint: BOOL): BOOL;
  external 'MoveWindow@user32.dll stdcall';
function BarVisible(W: HWND; Cmd: Integer): BOOL;
  external 'ShowWindow@user32.dll stdcall';
function Opacity(W: HWND; Key: Cardinal; Alpha: Byte; Flags: Cardinal): BOOL;
  external 'SetLayeredWindowAttributes@user32.dll stdcall';
function RoundedRegion(X,Y,Right,Bottom,W,H: Integer): THandle;
  external 'CreateRoundRectRgn@gdi32.dll stdcall';
function RectRegion(X,Y,Right,Bottom: Integer): THandle;
  external 'CreateRectRgn@gdi32.dll stdcall';
function ApplyRegion(W: HWND; Region: THandle; Redraw: BOOL): Integer;
  external 'SetWindowRgn@user32.dll stdcall';
function FreeRegion(Region: THandle): BOOL;
  external 'DeleteObject@gdi32.dll stdcall';

var
  Thumb: HWND;
  TimerID: UINT_PTR;
  TimerProc: NativeInt;
  LastPos, LastWidth, LastHeight, Grip, Fade, LastY, LastW, LastH: Integer;
  QuietAt: Int64;
  Dragging, WasDown: Boolean;

procedure SizeWizard;
var
  Work: TBarRect;
  UnitSize, Limit: Integer;
begin
  { 16:12 including the caption. Keep the wizard's minimum content size. }
  if not WorkArea(48, 0, Work, 0) then Exit;
  UnitSize := (WizardForm.Height + 2) div 3;
  if UnitSize * 4 < WizardForm.Width then UnitSize := (WizardForm.Width + 3) div 4;
  Limit := (Work.Right - Work.Left - ScaleX(24)) div 4;
  if UnitSize > Limit then UnitSize := Limit;
  Limit := (Work.Bottom - Work.Top - ScaleY(24)) div 3;
  if UnitSize > Limit then UnitSize := Limit;
  if (UnitSize * 4 >= WizardForm.Width) and (UnitSize * 3 >= WizardForm.Height) then begin
    WizardForm.Width := UnitSize * 4;
    WizardForm.Height := UnitSize * 3;
  end;
end;

procedure SetShape(Wnd: HWND; Region: THandle);
begin
  if Region <> 0 then
    if ApplyRegion(Wnd, Region, True) = 0 then FreeRegion(Region);
end;

procedure UpdateThumb(Wnd: HWND; Msg: UINT; ID: UINT_PTR; Tick: DWORD);
var
  Memo: TNewMemo;
  Info: TBarInfo;
  R: TBarRect;
  P: TBarPoint;
  Range, Track, H, Y, W, X, Delta, Alpha, Idle: Integer;
  Hot, Down: Boolean;
begin
  if (ID <> TimerID) or (TimerID = 0) or (Thumb = 0) then Exit;
  Memo := WizardForm.ReadyMemo;
  Info.Size := 28;
  Info.Mask := 7; { SIF_RANGE, SIF_PAGE, SIF_POS }
  if not ReadClient(Memo.Handle, R) then Exit;
  { Keep the native edit control's wheel, keyboard and line wrapping. Only
    clip the reserved non-client scrollbar; never resize the text on hover. }
  if (LastWidth <> R.Right) or (LastHeight <> R.Bottom) then begin
    LastWidth := R.Right;
    LastHeight := R.Bottom;
    SetShape(Memo.Handle, RectRegion(0, 0, R.Right, R.Bottom));
    LastW := 0;
  end;
  if not ReadScroll(Memo.Handle, 1, Info) then Info.Page := 0;
  Range := Info.Max - Info.Min + 1 - Integer(Info.Page);
  Track := R.Bottom - ScaleY(4);
  if (Info.Page = 0) or (Range <= 0) or (Track <= ScaleY(24)) then begin
    if Fade > 0 then BarVisible(Thumb, 0);
    Fade := 0;
    Dragging := False;
    Exit;
  end;
  H := Track * Integer(Info.Page) div (Range + Integer(Info.Page));
  if H < ScaleY(24) then H := ScaleY(24);
  if H >= Track then H := Track - 1;
  Y := ScaleY(2) + (Track - H) * (Info.Pos - Info.Min) div Range;
  if not CursorPosition(P) or not ToClient(Memo.Handle, P) then Exit;
  Hot := (Foreground = WizardForm.Handle) and (P.X >= R.Right - ScaleX(3))
    and (P.X < Memo.Width) and (P.Y >= 0) and (P.Y < R.Bottom);
  Down := (KeyState(1) < 0) and (Foreground = WizardForm.Handle);
  if not Down then Dragging := False;
  if Down and not WasDown and Hot and (P.Y >= Y) and (P.Y < Y + H) then begin
    Dragging := True;
    Grip := P.Y - Y;
  end;
  WasDown := Down;
  if Dragging then begin
    Y := P.Y - Grip;
    if Y < ScaleY(2) then Y := ScaleY(2);
    if Y > ScaleY(2) + Track - H then Y := ScaleY(2) + Track - H;
    Delta := ((Y - ScaleY(2)) * Range + (Track-H) div 2) div (Track-H)
      + Info.Min - Info.Pos;
    if Delta <> 0 then SendMessage(Memo.Handle, $B6, 0, Delta); { EM_LINESCROLL }
  end;
  if Hot or Dragging or (Info.Pos <> LastPos) then QuietAt := Tick;
  LastPos := Info.Pos;
  if (QuietAt = 0) or (Tick < QuietAt) or (Tick - QuietAt >= 760) then begin
    if Fade > 0 then BarVisible(Thumb, 0);
    Fade := 0;
    Exit;
  end;
  Idle := Tick - QuietAt;
  W := ScaleX(4);
  Alpha := 105;
  if Hot or Dragging then begin
    W := ScaleX(8);
    Alpha := 165;
  end;
  if Idle > 600 then Alpha := Alpha * (760 - Idle) div 160;
  X := Memo.Left + R.Right + (Memo.Width - R.Right - W) div 2;
  if (Y <> LastY) or (W <> LastW) or (H <> LastH) then begin
    MoveThumb(Thumb, X, Memo.Top + Y, W, H, True);
    SetShape(Thumb, RoundedRegion(0, 0, W+1, H+1, W, W));
    LastY := Y;
    LastW := W;
    LastH := H;
  end;
  if Fade <> Alpha then Opacity(Thumb, 0, Alpha, 2);
  if Fade = 0 then BarVisible(Thumb, 4);
  Fade := Alpha;
end;

procedure StopScroll;
begin
  if TimerID <> 0 then begin
    StopTimer(0, TimerID);
    ApplyRegion(WizardForm.ReadyMemo.Handle, 0, True);
  end;
  TimerID := 0;
  if Thumb <> 0 then BarVisible(Thumb, 0);
  Fade := 0;
  QuietAt := 0;
  Dragging := False;
end;

procedure CurPageChanged(CurPageID: Integer);
var
  Style: Cardinal;
begin
  StopScroll;
  if (CurPageID <> wpReady) or WizardSilent then Exit;
  if Thumb = 0 then begin
    Style := $40000004; { WS_CHILD, SS_BLACKRECT }
    if IsDarkInstallMode then Style := $40000006;
    Thumb := MakeThumb($80020, 'STATIC', '', Style, 0, 0, 1, 1,
      WizardForm.ReadyMemo.Parent.Handle, 0, 0, 0);
    if Thumb = 0 then Exit;
    if not Opacity(Thumb, 0, 0, 2) then begin
      Thumb := 0;
      Exit;
    end;
    TimerProc := CreateCallback(@UpdateThumb);
  end;
  LastPos := 0;
  LastWidth := 0;
  WasDown := KeyState(1) < 0;
  TimerID := BarTimer(0, 0, 20, TimerProc);
end;

procedure DeinitializeSetup;
begin
  StopScroll;
end;
