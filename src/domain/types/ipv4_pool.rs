#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Ipv4Pool {
    #[default]
    DocumentationNetworks,
    DocumentationNetworksThenIpv6,
}
