use serde::{Deserialize, Serialize};

#[derive(Serialize, Deserialize, Debug)]
pub struct CrashReport {
    /// The failure inducing input, minimized.
    /// If it's random bytes, it's encoded as base64 and base64: true is added
    pub input: String,
    /// What kind of oracle detected the bug.
    pub oracle: OracleType,
    pub bug_info: BugInfo,
    /// For this input (not including minimization) in ms
    pub execution_time: f64,
    pub minimization: Minimization,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub base64: bool, // pub coverage: Option<f64>,
}

#[derive(Serialize, Deserialize, Debug, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum OracleType {
    ReturnCode,
    Asan,
    Timeout,
}

impl From<&BugInfo> for OracleType {
    fn from(bug_info: &BugInfo) -> Self {
        match bug_info {
            BugInfo::ReturnCode(_) => OracleType::ReturnCode,
            BugInfo::Asan(_) => OracleType::Asan,
            BugInfo::Timeout(_) => OracleType::Timeout,
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case", untagged)]
pub enum BugInfo {
    ReturnCode(i64),
    Asan(AsanInfo),
    Timeout(f64),
}

impl BugInfo {
    pub fn equivalent(&self, other: &Self) -> bool {
        match (self, other) {
            (BugInfo::ReturnCode(a), BugInfo::ReturnCode(b)) => a == b,
            (BugInfo::Asan(a), BugInfo::Asan(b)) => a == b,
            (BugInfo::Timeout(_), BugInfo::Timeout(_)) => true,
            _ => false,
        }
    }
}

#[derive(Serialize, Deserialize, Debug, Eq, PartialEq)]
pub struct AsanInfo {
    pub file: String,
    pub line: u32,
    pub kind: AsanKind,
    #[serde(default)]
    pub specific: AsanKindMoreSpecific,
}

#[derive(Serialize, Deserialize, Debug, Eq, PartialEq)]
#[serde(rename_all = "snake_case")]
pub enum AsanKind {
    Heap,
    Stack,
    Global,
}

#[derive(Serialize, Deserialize, Debug, Eq, PartialEq, Default)]
#[serde(rename_all = "snake_case")]
pub enum AsanKindMoreSpecific {
    HeapBufferOverflow,
    StackBufferOverflow,
    AllocationSizeTooBig,
    Leak,
    GlobalBufferOverflow,
    SegmentationFault,
    #[default]
    Other,
}

impl AsanKindMoreSpecific {
    pub fn to_less_specific(&self) -> AsanKind {
        use AsanKindMoreSpecific::*;
        match self {
            HeapBufferOverflow | AllocationSizeTooBig | Leak => AsanKind::Heap,
            StackBufferOverflow | SegmentationFault | Other => AsanKind::Stack,
            GlobalBufferOverflow => AsanKind::Global,
        }
    }
}

#[derive(Serialize, Deserialize, Debug)]
pub struct Minimization {
    pub unminimized_size: u64,
    pub nb_steps: u64,
    pub execution_time: f64,
}
