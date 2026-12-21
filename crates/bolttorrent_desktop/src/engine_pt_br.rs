//! What the engine and the services say in English, in Brazilian Portuguese (`pt-BR`): the
//! reasons the user meets when something cannot be done. `present::engine_text` cuts a
//! message at ": " and asks here for each part; a part nobody knows here keeps its English
//! words. `{}` stands for what the message carries (a name, a path, a number) and goes into
//! Portuguese in the same order.

#[rustfmt::skip]
const SAYS: &[(&str, &str)] = &[
    ("The torrent is not running. Start it, then announce again", "O torrent não está em execução. Inicie-o e anuncie novamente"),
    ("The files of this download are being moved. Wait until the move finishes", "Os arquivos deste download estão sendo movidos. Aguarde a movimentação terminar"),
    ("Files seeded in Air cannot be deleted", "Arquivos semeados no Air não podem ser excluídos"),
    ("File is not selected for download", "O arquivo não está selecionado para download"),
    ("Could not open file", "Não foi possível abrir o arquivo"),
    ("Could not clear the saved piece verification data", "Não foi possível limpar os dados salvos de verificação das partes"),
    ("File selection is available only for downloads", "A seleção de arquivos está disponível apenas para downloads"),
    ("At least one file must be downloaded. To stop the whole download, pause it", "Pelo menos um arquivo precisa ser baixado. Para parar o download inteiro, pause-o"),
    ("File priority is available only for downloads. Air seeds every file it has", "A prioridade de arquivos está disponível apenas para downloads. O Air semeia todos os arquivos que possui"),
    ("No file at position {} in this torrent. Refresh the file list and try again", "Não há arquivo na posição {} neste torrent. Atualize a lista de arquivos e tente novamente"),
    ("No such file in the torrent", "Esse arquivo não existe no torrent"),
    ("Only incomplete downloads can be moved in the queue", "Apenas downloads incompletos podem ser movidos na fila"),
    ("Force start is available only for downloads. Air torrents never wait in a queue", "Forçar início está disponível apenas para downloads. Torrents do Air nunca aguardam na fila"),
    ("The ratio limit is available only for downloads", "O limite de proporção está disponível apenas para downloads"),
    ("The ratio limit must be a finite, non-negative number", "O limite de proporção deve ser um número finito e não negativo"),
    ("Seeding limits are available only for downloads. Air seeds your files until you pause it", "Os limites de semeadura estão disponíveis apenas para downloads. O Air semeia seus arquivos até que você o pause"),
    ("Air never removes your releases. Choose to stop seeding or super seeding", "O Air nunca remove seus lançamentos. Escolha parar a semeadura ou a super-semeadura"),
    ("The peer limit must be at least 1. Leave it empty for no limit", "O limite de peers deve ser de pelo menos 1. Deixe vazio para não limitar"),
    ("Peer limits must be at least 1. Leave the field empty for no limit", "Os limites de peers devem ser de pelo menos 1. Deixe o campo vazio para não limitar"),
    ("Maximum active torrents must be at least 1. Leave it empty for no limit", "O máximo de torrents ativos deve ser de pelo menos 1. Deixe vazio para não limitar"),
    ("Automatic management is for downloads. Air seeds your files where they are", "O gerenciamento automático é para downloads. O Air semeia seus arquivos onde eles estão"),
    ("Invalid tracker URL", "URL do tracker inválida"),
    ("There is no tracker at position {}. Refresh the tracker list and try again", "Não há tracker na posição {}. Atualize a lista de trackers e tente novamente"),
    ("This private torrent has only this tracker. Without it, nobody could find your seed, so it stays", "Este torrent privado tem apenas este tracker. Sem ele, ninguém encontraria seu seed, então ele permanece"),
    ("Saved, but the torrent could not switch to the new trackers. Pause and resume it", "Salvo, mas o torrent não pôde mudar para os novos trackers. Pause-o e retome"),
    ("Saved, but the torrent could not switch to the new web seeds. Pause and resume it", "Salvo, mas o torrent não pôde mudar para os novos web seeds. Pause-o e retome"),
    ("Air does not use web seeds", "O Air não usa web seeds"),
    ("they would go around the adapter", "eles contornariam o adaptador"),
    ("the server did not answer within 60 seconds", "o servidor não respondeu em 60 segundos"),
    ("the server did not answer within 5 minutes", "o servidor não respondeu em 5 minutos"),
    ("the list has no tracker addresses", "a lista não tem endereços de trackers"),
    ("Choose a folder to move the files to", "Escolha uma pasta para onde mover os arquivos"),
    ("The files are already in {}", "Os arquivos já estão em {}"),
    ("{}. Check the source drive before moving", "{}. Verifique a unidade de origem antes de mover"),
    ("Could not stop the download to move it. Try again", "Não foi possível parar o download para movê-lo. Tente novamente"),
    ("The move from {} to {} was interrupted. {} is not connected. Connect the drive and check again", "A movimentação de {} para {} foi interrompida. {} não está conectado. Conecte a unidade e verifique novamente"),
    ("The move from {} to {} was interrupted. A different disk is mounted at {}. Connect the drive and check again", "A movimentação de {} para {} foi interrompida. Outro disco está montado em {}. Conecte a unidade correta e verifique novamente"),
    ("The move from {} to {} was interrupted. Look at both folders, then check again to go on from {}", "A movimentação de {} para {} foi interrompida. Confira as duas pastas e verifique novamente para continuar de {}"),
    ("A move of these files was interrupted. Check again to go on from {}", "Uma movimentação desses arquivos foi interrompida. Verifique novamente para continuar de {}"),
    ("The files are being put back after an interrupted move. Try again when that is done", "Os arquivos estão sendo colocados de volta após uma movimentação interrompida. Tente novamente quando isso terminar"),
    ("Connect the drive of the interrupted move first", "Conecte primeiro a unidade da movimentação interrompida"),
    ("{} is not connected", "{} não está conectado"),
    ("The files could not be put back ({})", "Não foi possível colocar os arquivos de volta ({})"),
    ("Source size changed during the move", "O tamanho da origem mudou durante a movimentação"),
    ("A previous move still needs recovery", "Uma movimentação anterior ainda precisa de recuperação"),
    ("File move worker stopped", "O processo de movimentação de arquivos parou"),
    ("File recovery worker stopped", "O processo de recuperação de arquivos parou"),
    ("Unknown file in move manifest", "Arquivo desconhecido no manifesto de movimentação"),
    ("Destination already exists", "O destino já existe"),
    ("A different disk is mounted at {}", "Outro disco está montado em {}"),
    ("File already exists or changed", "O arquivo já existe ou foi alterado"),
    ("File already exists", "O arquivo já existe"),
    ("File missing from both folders", "Arquivo ausente em ambas as pastas"),
    ("File changed", "O arquivo foi alterado"),
    ("Source changed during copy", "A origem foi alterada durante a cópia"),
    ("Destination changed", "O destino foi alterado"),
    ("The saved folder has changed", "A pasta salva mudou"),
    ("Not a regular file", "Não é um arquivo comum"),
    ("Drive unavailable", "Unidade indisponível"),
    ("Choose the folder that holds the files", "Escolha a pasta onde estão os arquivos"),
    ("A download's files are moved with \"Move files\", which carries them over", "Os arquivos de um download são movidos com “Mover arquivos”, que os transfere para o novo local"),
    ("Could not rename {} to {}", "Não foi possível renomear {} para {}"),
    ("Could not open {}. Is its drive connected?", "Não foi possível abrir {}. A unidade está conectada?"),
    ("The files are not in {}. Put them back and check again. A check without them downloads them once more", "Os arquivos não estão em {}. Coloque-os de volta e verifique novamente. Uma verificação sem eles os baixará novamente"),
    ("{} of {} files are not in {}. Put them back and check again. A check without them downloads them once more", "{} de {} arquivos não estão em {}. Coloque-os de volta e verifique novamente. Uma verificação sem eles os baixará novamente"),
    ("{} is gone from the disk. Check the files again to download it once more", "{} não está mais no disco. Verifique os arquivos novamente para baixá-lo outra vez"),
    ("Removed from the list, but {} of {} files could not be deleted and stay in {}", "Removido da lista, mas {} de {} arquivos não puderam ser excluídos e permanecem em {}"),
    ("Could not remove at its share limit", "Não foi possível remover ao atingir o limite de compartilhamento"),
    ("it does not fit into the Recycle Bin", "ele não cabe na Lixeira"),
    ("Windows kept it", "o Windows o manteve"),
    ("The files of \"{}\" in this folder are still being deleted. Try again when that is done", "Os arquivos de “{}” nesta pasta ainda estão sendo excluídos. Tente novamente quando terminar"),
    ("Windows could not move the files to the Recycle Bin (code {})", "O Windows não conseguiu mover os arquivos para a Lixeira (código {})"),
    ("Expected an http:// or https:// link to a .torrent file", "Era esperado um link http:// ou https:// para um arquivo .torrent"),
    ("Invalid file:// link", "Link file:// inválido"),
    ("Unsupported link scheme {}://. Use HTTP(S), a magnet link, or a .torrent file", "Esquema de link {}:// não suportado. Use HTTP(S), um link magnet ou um arquivo .torrent"),
    ("Magnet metadata does not match the link", "Os metadados magnet não correspondem ao link"),
    ("The file list for this link is no longer available. Open the link again", "A lista de arquivos deste link não está mais disponível. Abra o link novamente"),
    ("Select at least one file", "Selecione pelo menos um arquivo"),
    ("No selectable file at index {} in the .torrent file", "Não há arquivo selecionável no índice {} do arquivo .torrent"),
    ("Unsafe name in .torrent file", "Nome inseguro no arquivo .torrent"),
    ("Unsafe Windows name in .torrent file", "Nome inseguro para o Windows no arquivo .torrent"),
    ("Unsafe download path", "Caminho de download inseguro"),
    ("Choose a download folder", "Escolha uma pasta de downloads"),
    ("Two files in the torrent would use the same path", "Dois arquivos do torrent usariam o mesmo caminho"),
    ("Two downloads use {}. Remove one from the list and keep its files", "Dois downloads usam {}. Remova um da lista e mantenha seus arquivos"),
    ("Could not check the file paths for torrent \"{}\"", "Não foi possível verificar os caminhos dos arquivos do torrent “{}”"),
    ("Every file of \"{}\" matches the excluded file names (Settings → Downloads), so there is nothing to download", "Todos os arquivos de “{}” correspondem aos nomes de arquivos excluídos (Configurações → Downloads), portanto não há nada para baixar"),
    ("error downloading the .torrent file", "erro ao baixar o arquivo .torrent"),
    ("invalid URL", "URL inválida"),
    ("too many redirects", "muitos redirecionamentos"),
    ("the server redirected without saying where", "o servidor redirecionou sem informar o destino"),
    ("the server redirected to a bad address", "o servidor redirecionou para um endereço inválido"),
    ("the server answered with HTTP status {}", "o servidor respondeu com o status HTTP {}"),
    ("the file is larger than {} bytes", "o arquivo é maior que {} bytes"),
    ("Another torrent is already being created", "Outro torrent já está sendo criado"),
    ("To seed a file, the torrent name must match the file name", "Para semear um arquivo, o nome do torrent deve ser igual ao nome do arquivo"),
    ("Piece size must be a power of two from 16 KiB to 64 MiB", "O tamanho da parte deve ser uma potência de dois, de 16 KiB a 64 MiB"),
    ("Choose an output .torrent file", "Escolha um arquivo .torrent de saída"),
    ("Choose an output folder for the .torrent file", "Escolha uma pasta de saída para o arquivo .torrent"),
    ("The .torrent file cannot be saved inside the source folder", "O arquivo .torrent não pode ser salvo dentro da pasta de origem"),
    ("The .torrent file cannot be the source file", "O arquivo .torrent não pode ser o arquivo de origem"),
    ("Could not find a free name for {}.torrent in {}", "Não foi possível encontrar um nome disponível para {}.torrent em {}"),
    ("Path must be valid Unicode", "O caminho deve ser Unicode válido"),
    ("Port must be between 1024 and 65535", "A porta deve estar entre 1024 e 65535"),
    ("Adapter unavailable", "Adaptador indisponível"),
    ("The download session is unavailable", "A sessão de download está indisponível"),
    ("Downloads cannot use Air's adapter", "Os downloads não podem usar o adaptador do Air"),
    ("LSD and UPnP are not available on Air", "LSD e UPnP não estão disponíveis no Air"),
    ("they would bypass the adapter", "eles contornariam o adaptador"),
    ("There is no category \"{}\". Add it in Settings first", "A categoria “{}” não existe. Adicione-a primeiro em Configurações"),
    ("There is no category \"{}\"", "A categoria “{}” não existe"),
    ("The RSS rules still have the category's old name", "As regras de RSS ainda usam o nome antigo da categoria"),
    ("The port is set in config.toml ({} = {}). Change it there and restart BoltTorrent", "A porta está definida em config.toml ({} = {}). Altere-a lá e reinicie o BoltTorrent"),
    ("{} could not be read when BoltTorrent started. Start it again, so that nothing in the file is lost", "Não foi possível ler {} ao iniciar o BoltTorrent. Reinicie-o para que nada no arquivo seja perdido"),
    ("Give every category a name", "Dê um nome a cada categoria"),
    ("There are two categories named \"{}\". Give them different names", "Há duas categorias chamadas “{}”. Dê nomes diferentes a elas"),
    ("The folder of category \"{}\" must be a full path, such as D:\\Downloads\\{}", "A pasta da categoria “{}” deve ser um caminho completo, como D:\\Downloads\\{}"),
    ("The folder of category \"{}\" must be a full path, such as /Users/you/Downloads/{}", "A pasta da categoria “{}” deve ser um caminho completo, como /Users/you/Downloads/{}"),
    ("Choose a full folder path to move finished downloads to, such as D:\\Done", "Escolha um caminho completo de pasta para mover os downloads concluídos, como D:\\Done"),
    ("Choose a full folder path to move finished downloads to, such as /Users/you/Done", "Escolha um caminho completo de pasta para mover os downloads concluídos, como /Users/you/Done"),
    ("Could not load the blocklist from {}", "Não foi possível carregar a lista de bloqueio de {}"),
    ("The blocklist at {} did not load within 2 minutes. Check the address", "A lista de bloqueio em {} não carregou em 2 minutos. Verifique o endereço"),
    ("{}. Check the address or the file", "{}. Verifique o endereço ou o arquivo"),
    ("there are no IP ranges in it", "não há faixas de IP nele"),
    ("Enter the address of the tracker list", "Digite o endereço da lista de trackers"),
    ("The tracker list address must be an http:// or https:// link", "O endereço da lista de trackers deve ser um link http:// ou https://"),
    ("The embedded tracker needs a port from 1 to 65535", "O tracker integrado precisa de uma porta de 1 a 65535"),
    ("Both ends of the range must be IPv4 or both IPv6", "Ambas as extremidades da faixa devem ser IPv4 ou ambas IPv6"),
    ("The range must go from the lower address to the higher one", "A faixa deve ir do endereço menor para o maior"),
    ("An IPv4 prefix is from /0 to /32", "Um prefixo IPv4 vai de /0 a /32"),
    ("An IPv6 prefix is from /0 to /128", "Um prefixo IPv6 vai de /0 a /128"),
    ("The SAM host is empty", "O host SAM está vazio"),
    ("The SAM host must be an address or a name, like 127.0.0.1", "O host SAM deve ser um endereço ou nome, como 127.0.0.1"),
    ("The SAM port must be 1 to 65535", "A porta SAM deve ser de 1 a 65535"),
    ("The number of tunnels must be {} to {}", "O número de túneis deve ser de {} a {}"),
    ("The tunnel length must be {} to {}", "O comprimento do túnel deve ser de {} a {}"),
    ("The length variance must be {} to {}", "A variação de comprimento deve ser de {} a {}"),
    ("Use HH:MM (00:00 to 23:59) for the times of the speed schedule", "Use HH:MM (00:00 a 23:59) para os horários da programação de velocidade"),
    ("Invalid address", "Endereço inválido"),
    ("{}. Use an address like 1.2.3.4:51413", "{}. Use um endereço como 1.2.3.4:51413"),
    ("Could not change the file associations", "Não foi possível alterar as associações de arquivo"),
    ("Could not read the certificate {}", "Não foi possível ler o certificado {}"),
    ("{} is not a PEM certificate", "{} não é um certificado PEM"),
    ("{} has no certificate in it", "{} não contém nenhum certificado"),
    ("Could not read the key {}", "Não foi possível ler a chave {}"),
    ("The certificate and the key do not fit together", "O certificado e a chave não correspondem"),
    ("No network adapter has the address {} now", "Nenhum adaptador de rede possui o endereço {} no momento"),
    ("Port {} is not available", "A porta {} não está disponível"),
    ("Player is still starting. Try again in a second", "O reprodutor ainda está iniciando. Tente novamente em um segundo"),
    ("Windows could not find an app for .m3u8 files ({}). Install a player such as VLC", "O Windows não encontrou um aplicativo para arquivos .m3u8 ({}). Instale um reprodutor, como o VLC"),
    ("macOS could not find an app for .m3u8 files ({}). Install a player such as VLC or IINA", "O macOS não encontrou um aplicativo para arquivos .m3u8 ({}). Instale um reprodutor, como o VLC ou IINA"),
    ("Could not change \"Open at login\"", "Não foi possível alterar “Abrir ao iniciar sessão”"),
    ("The saved password is damaged, or was saved on another Mac", "A senha salva está corrompida ou foi salva em outro Mac"),
    ("Could not write playlist", "Não foi possível gravar a playlist"),
    ("Write the address the mail comes from", "Informe o endereço de origem do e-mail"),
    ("Write at least one address to send to", "Informe pelo menos um endereço de destinatário"),
    ("Write the SMTP server, for example smtp.gmail.com", "Informe o servidor SMTP, por exemplo smtp.gmail.com"),
    ("The server address is not valid", "O endereço do servidor não é válido"),
    ("The port is not a number from 1 to 65535", "A porta não é um número de 1 a 65535"),
    ("Could not build the message", "Não foi possível montar a mensagem"),
    ("The saved password is damaged", "A senha salva está corrompida"),
    ("No such feed", "Esse feed não existe"),
    ("This feed is already in the list", "Este feed já está na lista"),
    ("Use an http:// or https:// address of the feed", "Use um endereço http:// ou https:// para o feed"),
    ("The address gives a web page, not a feed", "O endereço retorna uma página web, não um feed"),
    ("The answer is empty or not a feed", "A resposta está vazia ou não é um feed"),
    ("The answer is not valid XML", "A resposta não é um XML válido"),
    ("Not an RSS or Atom feed (it starts with <{}>)", "Não é um feed RSS ou Atom (começa com <{}>)"),
    ("The indexer answered with error {}", "O indexador respondeu com o erro {}"),
    ("the address is not valid", "o endereço não é válido"),
    ("the server answered {}", "o servidor respondeu {}"),
    ("the answer is larger than 8 MiB", "a resposta é maior que 8 MiB"),
    ("could not read the answer", "não foi possível ler a resposta"),
    ("The episode filter is not valid", "O filtro de episódios não é válido"),
    ("write it like 1x2;8-15;5;30-;", "escreva no formato 1x2;8-15;5;30-;"),
    ("Name the folder", "Dê um nome à pasta"),
    ("No such folder", "Essa pasta não existe"),
    ("There is a folder of this name already", "Já existe uma pasta com esse nome"),
    ("Rule \"{}\"", "Regra “{}”"),
    ("This is not a qBittorrent rules file", "Este não é um arquivo de regras do qBittorrent"),
    ("it is not JSON", "não é JSON"),
    ("it is not a JSON object of rules", "não é um objeto JSON de regras"),
    ("\"{}\" is not a rule", "“{}” não é uma regra"),
    ("No search indexers are switched on. Add a Jackett or Prowlarr indexer in Settings", "Nenhum indexador de busca está ativado. Adicione um indexador Jackett ou Prowlarr em Configurações"),
    ("the indexer did not answer in time", "o indexador não respondeu a tempo"),
    ("Indexer \"{}\"", "Indexador “{}”"),
    ("use the http:// address of its Torznab feed", "use o endereço http:// do seu feed Torznab"),
    ("Python didn't start", "O Python não iniciou"),
    ("the plugin didn't finish in {} s", "o plugin não concluiu em {} s"),
];

/// `s` by a pattern of `SAYS`: what it has in place of the `{}`s, if it is that message.
fn parts<'a>(pattern: &str, s: &'a str) -> Option<Vec<&'a str>> {
    let mut fixed = pattern.split("{}");
    let mut rest = s.strip_prefix(fixed.next()?)?;
    let mut found = Vec::new();
    let fixed: Vec<&str> = fixed.collect();
    for (i, f) in fixed.iter().enumerate() {
        let at = if i + 1 == fixed.len() {
            rest.strip_suffix(f)?.len()
        } else {
            rest.find(f)?
        };
        found.push(&rest[..at]);
        rest = &rest[at + f.len()..];
    }
    (rest.is_empty() && found.iter().all(|x| !x.is_empty())).then_some(found)
}

/// A part of the engine's message in Brazilian Portuguese, if it is known here.
pub fn say(s: &str) -> Option<String> {
    SAYS.iter().find_map(|(en, pt)| {
        let found = parts(en, s)?;
        let mut out = String::new();
        let mut pieces = pt.split("{}");
        out.push_str(pieces.next().unwrap_or_default());
        for (piece, x) in pieces.zip(found) {
            out.push_str(x);
            out.push_str(piece);
        }
        Some(out)
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        i18n::{Lang, TEST_LOCK, set_lang},
        present::engine_text,
    };

    #[test]
    fn every_known_message_reads_in_portuguese() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::PtBr);
        for (en, pt) in SAYS {
            assert!(!en.contains(": "), "{en:?} would be cut in two");
            assert_eq!(
                en.matches("{}").count(),
                pt.matches("{}").count(),
                "{en:?}: what it carries must be in both"
            );
            let said = engine_text(&en.replace("{}", "D7"));
            assert_eq!(said, pt.replace("{}", "D7"), "{en:?}");
            let after = engine_text(&format!("Torrent error: {}.", en.replace("{}", "D7")));
            let after = after.strip_prefix("Erro de torrent: ").expect(en);
            assert!(
                after.to_lowercase() == said.to_lowercase(),
                "{en:?}: {after}"
            );
        }
        set_lang(Lang::En);
    }

    #[test]
    fn whole_messages_of_the_engine() {
        let _g = TEST_LOCK.lock();
        set_lang(Lang::PtBr);
        assert_eq!(engine_text("Expected a magnet: link"), "É necessário um link magnet");
        assert_eq!(engine_text("The moon is full"), "The moon is full");
        set_lang(Lang::En);
    }
}
