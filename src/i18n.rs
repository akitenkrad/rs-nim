//! UI に表示する日本語・英語の文言．

use std::str::FromStr;

use crate::graphics::GraphicsReason;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Ja,
            Self::Ja => Self::En,
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        if value.eq_ignore_ascii_case("en") {
            Some(Self::En)
        } else if value.eq_ignore_ascii_case("ja") {
            Some(Self::Ja)
        } else {
            None
        }
    }

    pub const fn default_human_name(self) -> &'static str {
        Msg::HumanName.text(self)
    }

    pub const fn default_cpu_name(self) -> &'static str {
        Msg::CpuName.text(self)
    }

    pub fn print_move(self, index: usize, name: &str, heap: char, take: u32) -> String {
        match self {
            Self::En => format!("Move {index}: {name} {heap} {take}"),
            Self::Ja => format!("手数 {index}: {name} {heap} {take}"),
        }
    }

    pub fn print_heaps(self, heaps: &str) -> String {
        match self {
            Self::En => format!("  Heaps: {heaps}"),
            Self::Ja => format!("  山: {heaps}"),
        }
    }

    pub fn print_nim_sum(self, sum: u32) -> String {
        match self {
            Self::En => format!("  Nim-sum: {sum}"),
            Self::Ja => format!("  ニム和: {sum}"),
        }
    }

    pub fn print_winner(self, name: &str) -> String {
        match self {
            Self::En => format!("Winner: {name}"),
            Self::Ja => format!("勝者: {name}"),
        }
    }

    pub fn took(self, name: &str, heap: char, take: u32) -> String {
        match self {
            Self::En => format!("{name} took {take} from heap {heap}"),
            Self::Ja => format!("{name} が {heap} から {take} 個取りました"),
        }
    }

    pub fn take_from(self, heap: char, take: u32) -> String {
        match self {
            Self::En => format!("{take} from {heap}"),
            Self::Ja => format!("{heap} から {take} 個"),
        }
    }

    pub fn replay_position(self, position: usize) -> String {
        match self {
            Self::En => format!("Showing move {position}"),
            Self::Ja => format!("{position} 手目を表示しています"),
        }
    }

    pub fn winner(self, name: &str) -> String {
        match self {
            Self::En => format!("{name} wins"),
            Self::Ja => format!("{name} の勝ち"),
        }
    }

    pub fn record_saved(self, path: &str) -> String {
        match self {
            Self::En => format!("Record saved: {path}"),
            Self::Ja => format!("棋譜を保存しました: {path}"),
        }
    }

    pub fn record_save_failed(self, error: &dyn std::fmt::Display) -> String {
        match self {
            Self::En => format!("Failed to save record: {error}"),
            Self::Ja => format!("棋譜の保存に失敗しました: {error}"),
        }
    }

    pub fn terminal_too_small(self, min_width: u16, min_height: u16, width: u16, height: u16) -> String {
        match self {
            Self::En => format!("Terminal must be at least {min_width}x{min_height} (current: {width}x{height})"),
            Self::Ja => format!("端末を {min_width}x{min_height} 以上に広げてください (現在 {width}x{height})"),
        }
    }

    pub fn remaining(self, count: u32) -> String {
        match self {
            Self::En => count.to_string(),
            Self::Ja => format!("{count} 個"),
        }
    }

    pub fn turn_status(self, name: &str) -> String {
        match self {
            Self::En if name == self.default_human_name() => "Your turn".to_string(),
            Self::En => format!("{name}'s turn"),
            Self::Ja => format!("手番 {name}"),
        }
    }

    pub fn replay_moves(self, position: usize, total: usize) -> String {
        match self {
            Self::En => format!("Move {position}/{total}"),
            Self::Ja => format!("{position} / {total} 手"),
        }
    }

    pub fn turn_advantage(self, name: &str) -> String {
        match self {
            Self::En if name == self.default_human_name() => format!("  {name} are "),
            Self::En => format!("  {name} is "),
            Self::Ja => format!("  手番の{name}が "),
        }
    }

    pub fn hint_move(self, heap: char, take: u32) -> String {
        match self {
            Self::En => format!("Take {take} from {heap}"),
            Self::Ja => format!("{heap} から {take} 個"),
        }
    }

    pub fn hint_count(self, count: u32) -> String {
        match self {
            Self::En => count.to_string(),
            Self::Ja => format!("{count} 回"),
        }
    }

    pub fn replay_result_summary(self, moves: usize) -> String {
        match self {
            Self::En => format!("{moves} moves"),
            Self::Ja => format!("手数 {moves}"),
        }
    }

    /// 結果のカードのルールの行．
    pub fn card_rule(self, rule: &str) -> String {
        format!("{} {rule}", Msg::RuleLabel.text(self))
    }

    /// 結果のカードのヒントを使った回数の行．
    pub fn card_hints(self, hints: u32) -> String {
        match self {
            Self::En => format!("Hints {hints}"),
            Self::Ja => format!("ヒント {hints} 回"),
        }
    }

    /// 結果のカードのセッション戦績（勝ち・負け）．
    pub fn session_record(self, wins: u32, losses: u32) -> String {
        match self {
            Self::En => format!("{wins}W {losses}L"),
            Self::Ja => format!("{wins}勝 {losses}敗"),
        }
    }
}

impl FromStr for Lang {
    type Err = &'static str;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::from_str(value).ok_or("language must be 'en' or 'ja'")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    AppName,
    HumanName,
    CpuName,
    PrintEndUnfinished,
    RuleNormal,
    RuleMisere,
    RuleNormalShort,
    RuleMisereShort,
    DifficultyEasy,
    DifficultyNormal,
    DifficultyPerfect,
    SetupRandom,
    SetupClassic,
    HumanTurn,
    CpuThinking,
    HumanWonMessage,
    HumanLostMessage,
    ReplayBeginning,
    ReplayEnd,
    TaglineLead,
    TaglineDetail,
    StartGame,
    DifficultyLabel,
    RulesLabel,
    FirstPlayerLabel,
    HeapSetupLabel,
    LanguageLabel,
    LanguageValue,
    Quit,
    SettingsPanel,
    PressEnterStart,
    HeapsPanel,
    Paused,
    Playing,
    Finished,
    MoveLabel,
    SpeedLabel,
    RemainingLabel,
    RuleLabel,
    SelectLabel,
    PressEnterTake,
    NimSumPanel,
    ShowBinary,
    TryWithoutHint,
    FindWinningMove,
    Advantage,
    Disadvantage,
    MisereEndgame,
    PausedLong,
    AutoPlaying,
    ReplayPanel,
    ShowWinningMove,
    WinningMoveLabel,
    NoWinningMove,
    HintsUsed,
    HintPanel,
    RecordPanel,
    HelpPlayPause,
    HelpPrevNext,
    HelpStartEnd,
    HelpSpeed,
    HelpNimSum,
    HelpAgain,
    HelpSave,
    HelpTitle,
    HelpHeap,
    HelpCount,
    HelpTake,
    HelpHint,
    HelpNew,
    HelpBackOne,
    HelpBeginning,
    HumanWinHeadline,
    CpuWinHeadline,
    PerfectNoHintWin,
    About,
    AboutDescription,
    AboutRules,
    AboutRuleTake,
    AboutRuleEnd,
    AboutNimSum,
    AboutNimSumBinary,
    AboutNimSumZero,
    AboutNimSumMove,
    AboutNimSumMisere,
    AboutDifficulty,
    AboutEasy,
    AboutNormal,
    AboutPerfect,
    AboutControls,
    AboutControlPlay,
    AboutControlGame,
    AboutControlTitle,
    AboutVersion,
    AboutRepository,
    AboutBack,
    GraphicsDisabled,
    GraphicsNotTerminal,
    GraphicsMultiplexerAuto,
    GraphicsDetected,
    GraphicsExplicit,
    GraphicsExplicitWindowSize,
    GraphicsNoImageProtocol,
    GraphicsQueryUnavailable,
    GraphicsMissingCellSize,
    GraphicsModeLabel,
    GraphicsCellPixelsLabel,
    GraphicsReasonLabel,
    Yes,
    No,
    GraphicsDemoHint,
    GraphicsUnavailable,
    SessionScore,
    Blunders,
    BlunderLegend,
    WinningLegend,
}

impl Msg {
    #[cfg(test)]
    pub const ALL: &'static [Self] = &[
        Self::AppName,
        Self::HumanName,
        Self::CpuName,
        Self::PrintEndUnfinished,
        Self::RuleNormal,
        Self::RuleMisere,
        Self::RuleNormalShort,
        Self::RuleMisereShort,
        Self::DifficultyEasy,
        Self::DifficultyNormal,
        Self::DifficultyPerfect,
        Self::SetupRandom,
        Self::SetupClassic,
        Self::HumanTurn,
        Self::CpuThinking,
        Self::HumanWonMessage,
        Self::HumanLostMessage,
        Self::ReplayBeginning,
        Self::ReplayEnd,
        Self::TaglineLead,
        Self::TaglineDetail,
        Self::StartGame,
        Self::DifficultyLabel,
        Self::RulesLabel,
        Self::FirstPlayerLabel,
        Self::HeapSetupLabel,
        Self::LanguageLabel,
        Self::LanguageValue,
        Self::Quit,
        Self::SettingsPanel,
        Self::PressEnterStart,
        Self::HeapsPanel,
        Self::Paused,
        Self::Playing,
        Self::Finished,
        Self::MoveLabel,
        Self::SpeedLabel,
        Self::RemainingLabel,
        Self::RuleLabel,
        Self::SelectLabel,
        Self::PressEnterTake,
        Self::NimSumPanel,
        Self::ShowBinary,
        Self::TryWithoutHint,
        Self::FindWinningMove,
        Self::Advantage,
        Self::Disadvantage,
        Self::MisereEndgame,
        Self::PausedLong,
        Self::AutoPlaying,
        Self::ReplayPanel,
        Self::ShowWinningMove,
        Self::WinningMoveLabel,
        Self::NoWinningMove,
        Self::HintsUsed,
        Self::HintPanel,
        Self::RecordPanel,
        Self::HelpPlayPause,
        Self::HelpPrevNext,
        Self::HelpStartEnd,
        Self::HelpSpeed,
        Self::HelpNimSum,
        Self::HelpAgain,
        Self::HelpSave,
        Self::HelpTitle,
        Self::HelpHeap,
        Self::HelpCount,
        Self::HelpTake,
        Self::HelpHint,
        Self::HelpNew,
        Self::HelpBackOne,
        Self::HelpBeginning,
        Self::HumanWinHeadline,
        Self::CpuWinHeadline,
        Self::PerfectNoHintWin,
        Self::About,
        Self::AboutDescription,
        Self::AboutRules,
        Self::AboutRuleTake,
        Self::AboutRuleEnd,
        Self::AboutNimSum,
        Self::AboutNimSumBinary,
        Self::AboutNimSumZero,
        Self::AboutNimSumMove,
        Self::AboutNimSumMisere,
        Self::AboutDifficulty,
        Self::AboutEasy,
        Self::AboutNormal,
        Self::AboutPerfect,
        Self::AboutControls,
        Self::AboutControlPlay,
        Self::AboutControlGame,
        Self::AboutControlTitle,
        Self::AboutVersion,
        Self::AboutRepository,
        Self::AboutBack,
        Self::GraphicsDisabled,
        Self::GraphicsNotTerminal,
        Self::GraphicsMultiplexerAuto,
        Self::GraphicsDetected,
        Self::GraphicsExplicit,
        Self::GraphicsExplicitWindowSize,
        Self::GraphicsNoImageProtocol,
        Self::GraphicsQueryUnavailable,
        Self::GraphicsMissingCellSize,
        Self::GraphicsModeLabel,
        Self::GraphicsCellPixelsLabel,
        Self::GraphicsReasonLabel,
        Self::Yes,
        Self::No,
        Self::GraphicsDemoHint,
        Self::GraphicsUnavailable,
        Self::SessionScore,
        Self::Blunders,
        Self::BlunderLegend,
        Self::WinningLegend,
    ];

    pub const fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::AppName, _) => "N I M",
            (Self::HumanName, Lang::En) => "You",
            (Self::HumanName, Lang::Ja) => "あなた",
            (Self::CpuName, _) => "CPU",
            (Self::PrintEndUnfinished, Lang::En) => "End of record (unfinished)",
            (Self::PrintEndUnfinished, Lang::Ja) => "棋譜の終わり（未終局）",
            (Self::RuleNormal, Lang::En) => "Normal (taking the last stone wins)",
            (Self::RuleNormal, Lang::Ja) => "通常 (最後の1個を取ると勝ち)",
            (Self::RuleMisere, Lang::En) => "Misere (taking the last stone loses)",
            (Self::RuleMisere, Lang::Ja) => "ミゼール (最後の1個を取ると負け)",
            (Self::RuleNormalShort, Lang::En) => "Normal",
            (Self::RuleNormalShort, Lang::Ja) => "通常",
            (Self::RuleMisereShort, Lang::En) => "Misere",
            (Self::RuleMisereShort, Lang::Ja) => "ミゼール",
            (Self::DifficultyEasy, Lang::En) => "Easy",
            (Self::DifficultyEasy, Lang::Ja) => "やさしい",
            (Self::DifficultyNormal, Lang::En) => "Normal",
            (Self::DifficultyNormal, Lang::Ja) => "ふつう",
            (Self::DifficultyPerfect, Lang::En) => "Perfect (optimal)",
            (Self::DifficultyPerfect, Lang::Ja) => "最強 (必勝法)",
            (Self::SetupRandom, Lang::En) => "Random",
            (Self::SetupRandom, Lang::Ja) => "ランダム",
            (Self::SetupClassic, Lang::En) => "1-3-5-7 (classic)",
            (Self::SetupClassic, Lang::Ja) => "1-3-5-7 (古典)",
            (Self::HumanTurn, Lang::En) => "Your turn — pick a heap and a count, then Enter",
            (Self::HumanTurn, Lang::Ja) => "あなたの番です．山と個数を選んで Enter",
            (Self::CpuThinking, Lang::En) => "CPU is thinking",
            (Self::CpuThinking, Lang::Ja) => "CPU が考えています",
            (Self::HumanWonMessage, Lang::En) => "Congratulations!",
            (Self::HumanWonMessage, Lang::Ja) => "おめでとうございます！",
            (Self::HumanLostMessage, Lang::En) => "Better luck next time!",
            (Self::HumanLostMessage, Lang::Ja) => "残念…もう一度挑戦しましょう",
            (Self::ReplayBeginning, Lang::En) => "Start of record",
            (Self::ReplayBeginning, Lang::Ja) => "棋譜の先頭です",
            (Self::ReplayEnd, Lang::En) => "End of record",
            (Self::ReplayEnd, Lang::Ja) => "棋譜の終わり",
            (Self::TaglineLead, Lang::En) => "The mathematics of taking",
            (Self::TaglineLead, Lang::Ja) => "取り合いの数学",
            (Self::TaglineDetail, Lang::En) => "— completely solved by C. L. Bouton in 1902",
            (Self::TaglineDetail, Lang::Ja) => "— C. L. Bouton が 1902 年に完全に解いたゲーム",
            (Self::StartGame, Lang::En) => "Start Game",
            (Self::StartGame, Lang::Ja) => "ゲーム開始",
            (Self::DifficultyLabel, Lang::En) => "Difficulty",
            (Self::DifficultyLabel, Lang::Ja) => "難易度",
            (Self::RulesLabel, Lang::En) => "Rules",
            (Self::RulesLabel, Lang::Ja) => "ルール",
            (Self::FirstPlayerLabel, Lang::En) => "First",
            (Self::FirstPlayerLabel, Lang::Ja) => "先手",
            (Self::HeapSetupLabel, Lang::En) => "Heaps",
            (Self::HeapSetupLabel, Lang::Ja) => "山の配置",
            (Self::LanguageLabel, Lang::En) => "Language",
            (Self::LanguageLabel, Lang::Ja) => "言語",
            (Self::LanguageValue, Lang::En) => "English",
            (Self::LanguageValue, Lang::Ja) => "日本語",
            (Self::Quit, Lang::En) => "Quit",
            (Self::Quit, Lang::Ja) => "終了",
            (Self::SettingsPanel, Lang::En) => " Settings ",
            (Self::SettingsPanel, Lang::Ja) => " 設定 ",
            (Self::PressEnterStart, Lang::En) => "Press Enter to start",
            (Self::PressEnterStart, Lang::Ja) => "Enter で開始",
            (Self::HeapsPanel, Lang::En) => " Heaps ",
            (Self::HeapsPanel, Lang::Ja) => " 山 ",
            (Self::Paused, Lang::En) => "Paused",
            (Self::Paused, Lang::Ja) => "一時停止",
            (Self::Playing, Lang::En) => "Playing",
            (Self::Playing, Lang::Ja) => "再生中",
            (Self::Finished, Lang::En) => "Finished",
            (Self::Finished, Lang::Ja) => "再生終了",
            (Self::MoveLabel, Lang::En) => "Move",
            (Self::MoveLabel, Lang::Ja) => "手数",
            (Self::SpeedLabel, Lang::En) => "Speed",
            (Self::SpeedLabel, Lang::Ja) => "速度",
            (Self::RemainingLabel, Lang::En) => "Left",
            (Self::RemainingLabel, Lang::Ja) => "残り",
            (Self::RuleLabel, Lang::En) => "Rule",
            (Self::RuleLabel, Lang::Ja) => "ルール",
            (Self::SelectLabel, Lang::En) => "Select:",
            (Self::SelectLabel, Lang::Ja) => "選択:",
            (Self::PressEnterTake, Lang::En) => "Enter to take",
            (Self::PressEnterTake, Lang::Ja) => "Enter で取る",
            (Self::NimSumPanel, Lang::En) => " Nim-sum panel (b) ",
            (Self::NimSumPanel, Lang::Ja) => " ニム和パネル (b) ",
            (Self::ShowBinary, Lang::En) => "  Press b to show binary",
            (Self::ShowBinary, Lang::Ja) => "  b キーで 2進数を表示",
            (Self::TryWithoutHint, Lang::En) => "  Try without a hint first",
            (Self::TryWithoutHint, Lang::Ja) => "  まずはヒントなしで",
            (Self::FindWinningMove, Lang::En) => "  and find the winning move",
            (Self::FindWinningMove, Lang::Ja) => "  必勝手を探してみましょう",
            (Self::Advantage, Lang::En) => "ahead",
            (Self::Advantage, Lang::Ja) => "有利",
            (Self::Disadvantage, Lang::En) => "behind",
            (Self::Disadvantage, Lang::Ja) => "不利",
            (Self::MisereEndgame, Lang::En) => "  (misere endgame: parity of 1-heaps)",
            (Self::MisereEndgame, Lang::Ja) => "  (ミゼール終盤: 1の山の偶奇)",
            (Self::PausedLong, Lang::En) => "Paused",
            (Self::PausedLong, Lang::Ja) => "一時停止中",
            (Self::AutoPlaying, Lang::En) => "Auto-playing",
            (Self::AutoPlaying, Lang::Ja) => "自動再生中",
            (Self::ReplayPanel, Lang::En) => " Replay ",
            (Self::ReplayPanel, Lang::Ja) => " リプレイ ",
            (Self::ShowWinningMove, Lang::En) => "  Press h for a winning move",
            (Self::ShowWinningMove, Lang::Ja) => "  h キーで必勝手を表示",
            (Self::WinningMoveLabel, Lang::En) => "  Winning move: ",
            (Self::WinningMoveLabel, Lang::Ja) => "  必勝手: ",
            (Self::NoWinningMove, Lang::En) => "  No winning move — hang on",
            (Self::NoWinningMove, Lang::Ja) => "  必勝手なし．粘りましょう",
            (Self::HintsUsed, Lang::En) => "  Hints used ",
            (Self::HintsUsed, Lang::Ja) => "  ヒント使用 ",
            (Self::HintPanel, Lang::En) => " Hint (h) ",
            (Self::HintPanel, Lang::Ja) => " ヒント (h) ",
            (Self::RecordPanel, Lang::En) => " Record ",
            (Self::RecordPanel, Lang::Ja) => " 棋譜 ",
            (Self::HelpPlayPause, Lang::En) => "play/pause",
            (Self::HelpPlayPause, Lang::Ja) => "再生/停止",
            (Self::HelpPrevNext, Lang::En) => "prev/next",
            (Self::HelpPrevNext, Lang::Ja) => "前後",
            (Self::HelpStartEnd, Lang::En) => "start/end",
            (Self::HelpStartEnd, Lang::Ja) => "先頭/末尾",
            (Self::HelpSpeed, Lang::En) => "speed",
            (Self::HelpSpeed, Lang::Ja) => "速度",
            (Self::HelpNimSum, Lang::En) => "nim-sum",
            (Self::HelpNimSum, Lang::Ja) => "ニム和",
            (Self::HelpAgain, Lang::En) => "again",
            (Self::HelpAgain, Lang::Ja) => "もう一度",
            (Self::HelpSave, Lang::En) => "save",
            (Self::HelpSave, Lang::Ja) => "保存",
            (Self::HelpTitle, Lang::En) => "title",
            (Self::HelpTitle, Lang::Ja) => "タイトル",
            (Self::HelpHeap, Lang::En) => "heap",
            (Self::HelpHeap, Lang::Ja) => "山",
            (Self::HelpCount, Lang::En) => "count",
            (Self::HelpCount, Lang::Ja) => "個数",
            (Self::HelpTake, Lang::En) => "take",
            (Self::HelpTake, Lang::Ja) => "取る",
            (Self::HelpHint, Lang::En) => "hint",
            (Self::HelpHint, Lang::Ja) => "ヒント",
            (Self::HelpNew, Lang::En) => "new",
            (Self::HelpNew, Lang::Ja) => "新規",
            (Self::HelpBackOne, Lang::En) => "back one",
            (Self::HelpBackOne, Lang::Ja) => "1手戻る",
            (Self::HelpBeginning, Lang::En) => "beginning",
            (Self::HelpBeginning, Lang::Ja) => "先頭",
            (Self::HumanWinHeadline, Lang::En) => "*  You win!  *",
            (Self::HumanWinHeadline, Lang::Ja) => "*  あなたの勝ち！  *",
            (Self::CpuWinHeadline, Lang::En) => "CPU wins",
            (Self::CpuWinHeadline, Lang::Ja) => "CPU の勝ち",
            (Self::PerfectNoHintWin, Lang::En) => "You beat the perfect CPU without hints!",
            (Self::PerfectNoHintWin, Lang::Ja) => "最強 CPU にノーヒントで勝利！",
            (Self::About, Lang::En) => "About",
            (Self::About, Lang::Ja) => "このゲームについて",
            (Self::AboutDescription, Lang::En) => "Nim in your terminal: take stones in turn, and learn why the nim-sum wins.",
            (Self::AboutDescription, Lang::Ja) => "ターミナルで遊ぶニム．石を取り合いながら，ニム和で勝つ理由を学べます．",
            (Self::AboutRules, Lang::En) => "Rules",
            (Self::AboutRules, Lang::Ja) => "ルール",
            (Self::AboutRuleTake, Lang::En) => "On your turn, choose one heap and take one or more stones from it.",
            (Self::AboutRuleTake, Lang::Ja) => "手番では山を 1 つ選び，その山から石を 1 個以上取ります．",
            (Self::AboutRuleEnd, Lang::En) => "Normal: taking the last stone wins.  Misere: taking the last stone loses.",
            (Self::AboutRuleEnd, Lang::Ja) => "通常: 最後の石を取った方が勝ち．ミゼール: 取った方が負け．",
            (Self::AboutNimSum, Lang::En) => "Reading the nim-sum (b)",
            (Self::AboutNimSum, Lang::Ja) => "ニム和の読み方 (b)",
            (Self::AboutNimSumBinary, Lang::En) => "Each heap is written in binary; columns with an odd count of 1s are shaded.",
            (Self::AboutNimSumBinary, Lang::Ja) => "山の個数を 2 進数で並べ，1 が奇数個ある桁に色を付けます．",
            (Self::AboutNimSumZero, Lang::En) => "The = row is the nim-sum. At 0, the player to move loses to best play.",
            (Self::AboutNimSumZero, Lang::Ja) => "= の行がニム和．0 なら，相手が最善のとき手番側が負けます．",
            (Self::AboutNimSumMove, Lang::En) => "Otherwise some move makes it 0: that is the winning move (h shows it).",
            (Self::AboutNimSumMove, Lang::Ja) => "0 でなければ 0 にする手があり，それが必勝手です (h で表示)．",
            (Self::AboutNimSumMisere, Lang::En) => "Misere: play the same way until your move would leave no heap above 1.",
            (Self::AboutNimSumMisere, Lang::Ja) => "ミゼール: 2 個以上の山が無くなる手までは同じ考え方です．",
            (Self::AboutDifficulty, Lang::En) => "Difficulty",
            (Self::AboutDifficulty, Lang::Ja) => "難しさ",
            (Self::AboutEasy, Lang::En) => "Easy: plays the winning move 20% of the time, otherwise a random move.",
            (Self::AboutEasy, Lang::Ja) => "やさしい: 必勝手を 20% の確率で選び，それ以外はでたらめに取ります．",
            (Self::AboutNormal, Lang::En) => "Normal: plays the winning move 65% of the time, otherwise a random move.",
            (Self::AboutNormal, Lang::Ja) => "ふつう: 必勝手を 65% の確率で選び，それ以外はでたらめに取ります．",
            (Self::AboutPerfect, Lang::En) => "Perfect: always plays it; when none exists, takes 1 from the largest heap.",
            (Self::AboutPerfect, Lang::Ja) => "最強: 必勝手を必ず選び，無いときは最大の山から 1 個だけ取ります．",
            (Self::AboutControls, Lang::En) => "Controls",
            (Self::AboutControls, Lang::Ja) => "操作",
            (Self::AboutControlPlay, Lang::En) => "←→ heap   ↓ more ↑ fewer / 1-9 count   Enter take   h hint   b nim-sum",
            (Self::AboutControlPlay, Lang::Ja) => "←→ 山   ↓ 増やす ↑ 減らす / 1-9 個数   Enter 取る   h ヒント   b ニム和",
            (Self::AboutControlGame, Lang::En) => "s save record   n new game   t title   q quit",
            (Self::AboutControlGame, Lang::Ja) => "s 棋譜を保存   n 新しい対局   t タイトルへ   q 終了",
            (Self::AboutControlTitle, Lang::En) => "Title: d difficulty  r rule  f first  p heaps  l language  a About",
            (Self::AboutControlTitle, Lang::Ja) => "タイトル: d 難易度  r ルール  f 先手  p 山  l 言語  a このゲームについて",
            (Self::AboutVersion, Lang::En) => "Version",
            (Self::AboutVersion, Lang::Ja) => "バージョン",
            (Self::AboutRepository, Lang::En) => "Repository",
            (Self::AboutRepository, Lang::Ja) => "リポジトリ",
            (Self::AboutBack, Lang::En) => "Esc / a / q: back to the title",
            (Self::AboutBack, Lang::Ja) => "Esc / a / q: タイトルに戻る",
            (Self::GraphicsDisabled, Lang::En) => "images are turned off (--graphics off)",
            (Self::GraphicsDisabled, Lang::Ja) => "画像を使わない設定です (--graphics off)",
            (Self::GraphicsNotTerminal, Lang::En) => "standard input or output is not a terminal",
            (Self::GraphicsNotTerminal, Lang::Ja) => "標準入力か標準出力が端末ではありません",
            (Self::GraphicsMultiplexerAuto, Lang::En) => "auto does not use images inside tmux or screen; choose a protocol explicitly",
            (Self::GraphicsMultiplexerAuto, Lang::Ja) => "tmux・screen の中では auto は画像を使いません．方式を明示してください",
            (Self::GraphicsDetected, Lang::En) => "the terminal answered the query with",
            (Self::GraphicsDetected, Lang::Ja) => "端末への問い合わせで検出した方式:",
            (Self::GraphicsExplicit, Lang::En) => "was chosen with --graphics",
            (Self::GraphicsExplicit, Lang::Ja) => "を --graphics で指定しています",
            (Self::GraphicsExplicitWindowSize, Lang::En) => "the chosen protocol uses a cell size computed from the window size",
            (Self::GraphicsExplicitWindowSize, Lang::Ja) => "指定した方式に，ウィンドウの大きさから求めた 1 セルの画素数を使います",
            (Self::GraphicsNoImageProtocol, Lang::En) => "the terminal answered but supports no image protocol",
            (Self::GraphicsNoImageProtocol, Lang::Ja) => "端末は応答しましたが，画像方式に対応していません",
            (Self::GraphicsQueryUnavailable, Lang::En) => "the terminal did not answer the image query",
            (Self::GraphicsQueryUnavailable, Lang::Ja) => "端末が画像の問い合わせに応答しませんでした",
            (Self::GraphicsMissingCellSize, Lang::En) => "the size of one cell in pixels is unknown",
            (Self::GraphicsMissingCellSize, Lang::Ja) => "1 セルの画素数が分かりません",
            (Self::GraphicsModeLabel, Lang::En) => "Protocol",
            (Self::GraphicsModeLabel, Lang::Ja) => "方式",
            (Self::GraphicsCellPixelsLabel, Lang::En) => "Cell size",
            (Self::GraphicsCellPixelsLabel, Lang::Ja) => "1 セルの画素数",
            (Self::GraphicsReasonLabel, Lang::En) => "Reason",
            (Self::GraphicsReasonLabel, Lang::Ja) => "理由",
            (Self::Yes, Lang::En) => "yes",
            (Self::Yes, Lang::Ja) => "あり",
            (Self::No, Lang::En) => "no",
            (Self::No, Lang::Ja) => "なし",
            (Self::GraphicsDemoHint, Lang::En) => "Press any key to close",
            (Self::GraphicsDemoHint, Lang::Ja) => "いずれかのキーで閉じます",
            (Self::GraphicsUnavailable, Lang::En) => "No image protocol in use",
            (Self::GraphicsUnavailable, Lang::Ja) => "画像は使いません",
            (Self::SessionScore, Lang::En) => "Session",
            (Self::SessionScore, Lang::Ja) => "今回の戦績",
            (Self::Blunders, Lang::En) => "Blunders",
            (Self::Blunders, Lang::Ja) => "悪手の数",
            (Self::BlunderLegend, Lang::En) => "Blunder",
            (Self::BlunderLegend, Lang::Ja) => "悪手",
            (Self::WinningLegend, Lang::En) => "Winning:",
            (Self::WinningLegend, Lang::Ja) => "勝ち:",
        }
    }
}

/// 画像方式の判定理由（[`GraphicsReason`]）を英日の文言にする．共通 crate は文言を持たない．
pub trait GraphicsReasonText {
    fn text(self, lang: Lang) -> String;
}

impl GraphicsReasonText for GraphicsReason {
    fn text(self, lang: Lang) -> String {
        match self {
            Self::Disabled => Msg::GraphicsDisabled.text(lang).to_owned(),
            Self::NotTerminal => Msg::GraphicsNotTerminal.text(lang).to_owned(),
            Self::MultiplexerAuto => Msg::GraphicsMultiplexerAuto.text(lang).to_owned(),
            Self::Detected(mode) => format!("{} {mode}", Msg::GraphicsDetected.text(lang)),
            Self::Explicit(mode) => format!("{mode} {}", Msg::GraphicsExplicit.text(lang)),
            Self::ExplicitWithWindowSize => Msg::GraphicsExplicitWindowSize.text(lang).to_owned(),
            Self::NoImageProtocol => Msg::GraphicsNoImageProtocol.text(lang).to_owned(),
            Self::QueryUnavailable => Msg::GraphicsQueryUnavailable.text(lang).to_owned(),
            Self::MissingCellSize(mode) => format!("{mode}: {}", Msg::GraphicsMissingCellSize.text(lang)),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{GraphicsReasonText as _, Lang, Msg};
    use crate::graphics::{GraphicsMode, GraphicsReason};

    #[test]
    fn language_defaults_to_english_and_toggles() {
        assert_eq!(Lang::default(), Lang::En);
        assert_eq!(Lang::En.toggle(), Lang::Ja);
        assert_eq!(Lang::Ja.toggle(), Lang::En);
        assert_eq!(Lang::En.turn_status("You"), "Your turn");
        assert_eq!(Lang::En.turn_status("CPU"), "CPU's turn");
        assert_eq!(Lang::Ja.turn_status("あなた"), "手番 あなた");
    }

    #[test]
    fn language_parsing_is_ascii_case_insensitive() {
        assert_eq!(Lang::from_str("en"), Some(Lang::En));
        assert_eq!(Lang::from_str("EN"), Some(Lang::En));
        assert_eq!(Lang::from_str("ja"), Some(Lang::Ja));
        assert_eq!(Lang::from_str("Ja"), Some(Lang::Ja));
        assert_eq!(Lang::from_str(""), None);
        assert_eq!(Lang::from_str("jp"), None);
    }

    #[test]
    fn every_message_has_distinct_non_empty_translations() {
        for &msg in Msg::ALL {
            let en = msg.text(Lang::En);
            let ja = msg.text(Lang::Ja);
            assert!(!en.is_empty(), "missing English text for {msg:?}");
            assert!(!ja.is_empty(), "missing Japanese text for {msg:?}");
            if !matches!(msg, Msg::CpuName | Msg::AppName) {
                assert_ne!(en, ja, "translations should differ for {msg:?}");
            }
        }
    }

    #[test]
    fn every_graphics_reason_has_english_and_japanese_text() {
        let reasons = [
            GraphicsReason::Disabled,
            GraphicsReason::NotTerminal,
            GraphicsReason::MultiplexerAuto,
            GraphicsReason::Detected(GraphicsMode::Kitty),
            GraphicsReason::Explicit(GraphicsMode::Sixel),
            GraphicsReason::ExplicitWithWindowSize,
            GraphicsReason::NoImageProtocol,
            GraphicsReason::QueryUnavailable,
            GraphicsReason::MissingCellSize(GraphicsMode::Iterm2),
        ];
        for reason in reasons {
            let en = reason.text(Lang::En);
            let ja = reason.text(Lang::Ja);
            assert!(!en.is_empty() && !ja.is_empty(), "{reason:?}");
            assert_ne!(en, ja, "{reason:?}");
        }
        assert!(GraphicsReason::Detected(GraphicsMode::Kitty).text(Lang::En).ends_with("kitty"));
        assert!(GraphicsReason::Explicit(GraphicsMode::Sixel).text(Lang::Ja).starts_with("sixel"));
    }
}
