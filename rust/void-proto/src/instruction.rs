#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Instruction {
    FriendAdd(String),
    FriendDelete(String),
    IgnoreAdd(String),
    IgnoreDelete(String),
    ClanChatJoin(String),
    ClanChatKick(String),
    ClanChatRank(String, i32),
    ChatTypeChange(i32),
    EnterString(String),
    EnterName(String),
    EnterInt(i32),
    ExecuteCommand {
        command: String,
        automatic: bool,
        tab: bool,
    },
    InteractDialogue {
        interface_id: i32,
        component_id: i32,
        button: i32,
    },
    InteractDialogueItem(i32),
    ExamineItem(i32),
    ExamineNpc(i32),
    ExamineObject(i32),
    InteractFloorItem {
        id: i32,
        x: i32,
        y: i32,
        option: i32,
    },
    InteractInterfaceFloorItem {
        floor_item: i32,
        x: i32,
        y: i32,
        interface_id: i32,
        component_id: i32,
        item_id: i32,
        item_slot: i32,
    },
    InteractInterfaceItem {
        from_item: i32,
        to_item: i32,
        from_slot: i32,
        to_slot: i32,
        from_id: i32,
        from_component_id: i32,
        to_id: i32,
        to_component_id: i32,
    },
    InteractInterfaceNpc {
        npc: i32,
        interface_id: i32,
        component_id: i32,
        item_id: i32,
        slot: i32,
    },
    InteractInterfaceObject {
        object_id: i32,
        x: i32,
        y: i32,
        interface_id: i32,
        component_id: i32,
        item: i32,
        index: i32,
    },
    InteractInterfacePlayer {
        index: i32,
        interface_id: i32,
        component_id: i32,
        item_id: i32,
        slot: i32,
    },
    InteractInterface {
        interface_id: i32,
        component_id: i32,
        item_id: i32,
        item_slot: i32,
        option: i32,
    },
    MoveInventoryItem {
        from_id: i32,
        from_component_id: i32,
        from_item_id: i32,
        from_slot: i32,
        to_id: i32,
        to_component_id: i32,
        to_item_id: i32,
        to_slot: i32,
    },
    InteractNpc {
        npc_index: i32,
        option: i32,
    },
    InteractObject {
        object_id: i32,
        x: i32,
        y: i32,
        option: i32,
    },
    InteractPlayer {
        index: i32,
        option: i32,
    },
    ChatPrivate {
        name: String,
        message: String,
    },
    QuickChatPrivate {
        name: String,
        file: i32,
        data: Vec<u8>,
    },
    ChatPublic {
        message: String,
        effects: i32,
    },
    QuickChatPublic {
        script: i32,
        file: i32,
        data: Vec<u8>,
    },
    FinishRegionLoad,
    ReportAbuse {
        name: String,
        kind: i32,
        integer: i32,
        message: String,
    },
    ChangeDisplayMode {
        display_mode: i32,
        width: i32,
        height: i32,
        antialias_level: i32,
    },
    Walk {
        x: i32,
        y: i32,
        minimap: bool,
    },
    SongEnd(i32),
    WorldMapClick(i32),
    InterfaceClosed,
}

pub fn interface_id(packed: u32) -> i32 {
    (packed >> 16) as i32
}

pub fn component_id(packed: u32) -> i32 {
    (packed & 0xffff) as i32
}
