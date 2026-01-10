#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RequestCommand {
    PrintStart = 0x01,
    PageStart = 0x03,
    PrinterLog = 0x05,
    PrinterConfig2 = 0x07,
    GetKeyFunction = 0x09,
    AntiFake = 0x0b,
    GetPrintQuality = 0x0d,
    GetCurrentTimeFormat = 0x12,
    SetPageSize = 0x13,
    PrintQuantity = 0x15,
    RfidInfo = 0x1a,
    RfidInfo2 = 0x1c,
    PrintClear = 0x20,
    SetDensity = 0x21,
    SetLabelType = 0x23,
    SetAutoShutdownTime = 0x27,
    PrinterReset = 0x28,
    PrinterInfo = 0x40,
    RfidSuccessTimes = 0x54,
    SoundSettings = 0x58,
    CalibrateHeight = 0x59,
    PrintTestPage = 0x5a,
    WriteRFID = 0x70,
    PrintBitmapRowIndexed = 0x83,
    PrintEmptyRow = 0x84,
    PrintBitmapRow = 0x85,
    PrinterCheckLine = 0x86,
    LabelPositioningCalibration = 0x8e,
    FirmwareCrc = 0x91,
    FirmwareCommit = 0x92,
    FirmwareChunk = 0x9b,
    FirmwareNoMoreChunks = 0x9c,
    GetPrinterConfigurationWifi = 0xa2,
    PrintStatus = 0xa3,
    PrinterStatusData = 0xa5,
    PrinterConfig = 0xaf,
    Connect = 0xc1,
    CancelPrint = 0xda,
    Heartbeat = 0xdc,
    PageEnd = 0xe3,
    PrintEnd = 0xf3,
    StartFirmwareUpgrade = 0xf5,
}

impl RequestCommand {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x01 => Some(Self::PrintStart),
            0x03 => Some(Self::PageStart),
            0x05 => Some(Self::PrinterLog),
            0x07 => Some(Self::PrinterConfig2),
            0x09 => Some(Self::GetKeyFunction),
            0x0b => Some(Self::AntiFake),
            0x0d => Some(Self::GetPrintQuality),
            0x12 => Some(Self::GetCurrentTimeFormat),
            0x13 => Some(Self::SetPageSize),
            0x15 => Some(Self::PrintQuantity),
            0x1a => Some(Self::RfidInfo),
            0x1c => Some(Self::RfidInfo2),
            0x20 => Some(Self::PrintClear),
            0x21 => Some(Self::SetDensity),
            0x23 => Some(Self::SetLabelType),
            0x27 => Some(Self::SetAutoShutdownTime),
            0x28 => Some(Self::PrinterReset),
            0x40 => Some(Self::PrinterInfo),
            0x54 => Some(Self::RfidSuccessTimes),
            0x58 => Some(Self::SoundSettings),
            0x59 => Some(Self::CalibrateHeight),
            0x5a => Some(Self::PrintTestPage),
            0x70 => Some(Self::WriteRFID),
            0x83 => Some(Self::PrintBitmapRowIndexed),
            0x84 => Some(Self::PrintEmptyRow),
            0x85 => Some(Self::PrintBitmapRow),
            0x86 => Some(Self::PrinterCheckLine),
            0x8e => Some(Self::LabelPositioningCalibration),
            0x91 => Some(Self::FirmwareCrc),
            0x92 => Some(Self::FirmwareCommit),
            0x9b => Some(Self::FirmwareChunk),
            0x9c => Some(Self::FirmwareNoMoreChunks),
            0xa2 => Some(Self::GetPrinterConfigurationWifi),
            0xa3 => Some(Self::PrintStatus),
            0xa5 => Some(Self::PrinterStatusData),
            0xaf => Some(Self::PrinterConfig),
            0xc1 => Some(Self::Connect),
            0xda => Some(Self::CancelPrint),
            0xdc => Some(Self::Heartbeat),
            0xe3 => Some(Self::PageEnd),
            0xf3 => Some(Self::PrintEnd),
            0xf5 => Some(Self::StartFirmwareUpgrade),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ResponseCommand {
    NotSupported = 0x00,
    PrintStart = 0x02,
    PageStart = 0x04,
    PrinterLog = 0x06,
    PrinterConfig2 = 0x08,
    GetKeyFunction = 0x0a,
    AntiFake = 0x0c,
    GetPrintQuality = 0x0d,
    GetCurrentTimeFormat = 0x11,
    SetPageSize = 0x14,
    PrintQuantity = 0x16,
    RfidInfo = 0x1b,
    RfidInfo2 = 0x1d,
    PrintClear = 0x30,
    SetDensity = 0x31,
    SetLabelType = 0x33,
    SetAutoShutdownTime = 0x37,
    PrinterReset = 0x38,
    PrinterInfoDensity = 0x41,
    PrinterInfoSpeed = 0x42,
    PrinterInfoLabelType = 0x43,
    PrinterInfoLanguage = 0x46,
    PrinterInfoAutoShutDownTime = 0x47,
    PrinterInfoPrinterCode = 0x48,
    PrinterInfoSoftWareVersion = 0x49,
    PrinterInfoChargeLevel = 0x4a,
    PrinterInfoSerialNumber = 0x4b,
    PrinterInfoHardWareVersion = 0x4c,
    PrinterInfoBluetoothAddress = 0x4d,
    PrinterInfoArea = 0x4f,
    RfidSuccessTimes = 0x64,
    SoundSettings = 0x68,
    CalibrateHeight = 0x69,
    PrintTestPage = 0x6a,
    WriteRFID = 0x71,
    LabelPositioningCalibration = 0x8f,
    RequestFirmwareCrc = 0x90,
    RequestFirmwareChunk = 0x9a,
    FirmwareCheckResult = 0x9d,
    FirmwareResult = 0x9e,
    GetPrinterConfigurationWifi = 0xb2,
    PrintStatus = 0xb3,
    PrinterStatusData = 0xb5,
    PrinterConfig = 0xbf,
    Connect = 0xc2,
    ResetTimeout = 0xc6,
    CancelPrint = 0xd0,
    PrinterCheckLine = 0xd3,
    HeartbeatAdvanced2 = 0xd9,
    PrintError = 0xdb,
    HeartbeatAdvanced1 = 0xdd,
    HeartbeatBasic = 0xde,
    HeartbeatUnknown = 0xdf,
    PrinterPageIndex = 0xe0,
    PageEnd = 0xe4,
    PrintEnd = 0xf4,
    StartFirmwareUpgrade = 0xf6,
}

impl ResponseCommand {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0x00 => Some(Self::NotSupported),
            0x02 => Some(Self::PrintStart),
            0x04 => Some(Self::PageStart),
            0x06 => Some(Self::PrinterLog),
            0x08 => Some(Self::PrinterConfig2),
            0x0a => Some(Self::GetKeyFunction),
            0x0c => Some(Self::AntiFake),
            0x0d => Some(Self::GetPrintQuality),
            0x11 => Some(Self::GetCurrentTimeFormat),
            0x14 => Some(Self::SetPageSize),
            0x16 => Some(Self::PrintQuantity),
            0x1b => Some(Self::RfidInfo),
            0x1d => Some(Self::RfidInfo2),
            0x30 => Some(Self::PrintClear),
            0x31 => Some(Self::SetDensity),
            0x33 => Some(Self::SetLabelType),
            0x37 => Some(Self::SetAutoShutdownTime),
            0x38 => Some(Self::PrinterReset),
            0x41 => Some(Self::PrinterInfoDensity),
            0x42 => Some(Self::PrinterInfoSpeed),
            0x43 => Some(Self::PrinterInfoLabelType),
            0x46 => Some(Self::PrinterInfoLanguage),
            0x47 => Some(Self::PrinterInfoAutoShutDownTime),
            0x48 => Some(Self::PrinterInfoPrinterCode),
            0x49 => Some(Self::PrinterInfoSoftWareVersion),
            0x4a => Some(Self::PrinterInfoChargeLevel),
            0x4b => Some(Self::PrinterInfoSerialNumber),
            0x4c => Some(Self::PrinterInfoHardWareVersion),
            0x4d => Some(Self::PrinterInfoBluetoothAddress),
            0x4f => Some(Self::PrinterInfoArea),
            0x64 => Some(Self::RfidSuccessTimes),
            0x68 => Some(Self::SoundSettings),
            0x69 => Some(Self::CalibrateHeight),
            0x6a => Some(Self::PrintTestPage),
            0x71 => Some(Self::WriteRFID),
            0x8f => Some(Self::LabelPositioningCalibration),
            0x90 => Some(Self::RequestFirmwareCrc),
            0x9a => Some(Self::RequestFirmwareChunk),
            0x9d => Some(Self::FirmwareCheckResult),
            0x9e => Some(Self::FirmwareResult),
            0xb2 => Some(Self::GetPrinterConfigurationWifi),
            0xb3 => Some(Self::PrintStatus),
            0xb5 => Some(Self::PrinterStatusData),
            0xbf => Some(Self::PrinterConfig),
            0xc2 => Some(Self::Connect),
            0xc6 => Some(Self::ResetTimeout),
            0xd0 => Some(Self::CancelPrint),
            0xd3 => Some(Self::PrinterCheckLine),
            0xd9 => Some(Self::HeartbeatAdvanced2),
            0xdb => Some(Self::PrintError),
            0xdd => Some(Self::HeartbeatAdvanced1),
            0xde => Some(Self::HeartbeatBasic),
            0xdf => Some(Self::HeartbeatUnknown),
            0xe0 => Some(Self::PrinterPageIndex),
            0xe4 => Some(Self::PageEnd),
            0xf4 => Some(Self::PrintEnd),
            0xf6 => Some(Self::StartFirmwareUpgrade),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum PrinterInfoType {
    Density = 1,
    Speed = 2,
    LabelType = 3,
    Language = 6,
    AutoShutdownTime = 7,
    PrinterModel = 8,
    SoftwareVersion = 9,
    BatteryLevel = 10,
    SerialNumber = 11,
    HardwareVersion = 12,
    BluetoothAddress = 13,
    Area = 15,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum LabelType {
    #[default]
    WithGaps = 1,
    Black = 2,
    Continuous = 3,
    Perforated = 4,
    Transparent = 5,
}

impl LabelType {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::WithGaps),
            2 => Some(Self::Black),
            3 => Some(Self::Continuous),
            4 => Some(Self::Perforated),
            5 => Some(Self::Transparent),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeartbeatType {
    Basic,
    Advanced1,
    Advanced2,
    Unknown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum AutoShutdownTime {
    Minutes15 = 1,
    Minutes30 = 2,
    Minutes45 = 3,
    Minutes60 = 4,
    Never = 5,
}

impl AutoShutdownTime {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            1 => Some(Self::Minutes15),
            2 => Some(Self::Minutes30),
            3 => Some(Self::Minutes45),
            4 => Some(Self::Minutes60),
            5 => Some(Self::Never),
            _ => None,
        }
    }

    pub fn minutes(&self) -> Option<u32> {
        match self {
            Self::Minutes15 => Some(15),
            Self::Minutes30 => Some(30),
            Self::Minutes45 => Some(45),
            Self::Minutes60 => Some(60),
            Self::Never => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum ConnectResult {
    Success = 0,
    Busy = 1,
    Failed = 2,
}

impl ConnectResult {
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Success),
            1 => Some(Self::Busy),
            2 => Some(Self::Failed),
            _ => None,
        }
    }
}
