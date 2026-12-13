use crate::solr::{ClusterStatus, ZkNodeInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloudSubTab {
    Topology,
    ZooKeeper,
}

#[derive(Debug, Clone)]
pub struct CloudState {
    pub sub_tab: CloudSubTab,
    pub cluster: Option<ClusterStatus>,
    pub scroll: u16,
    pub zk_node: Option<ZkNodeInfo>,
    pub zk_selected_child: usize,
    pub zk_data_scroll: u16,
    pub loading: bool,
    pub error: Option<String>,
}

impl Default for CloudState {
    fn default() -> Self {
        Self {
            sub_tab: CloudSubTab::Topology,
            cluster: None,
            scroll: 0,
            zk_node: None,
            zk_selected_child: 0,
            zk_data_scroll: 0,
            loading: false,
            error: None,
        }
    }
}
