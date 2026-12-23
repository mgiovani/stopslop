use super::words::stem;
use std::collections::HashSet;
use std::sync::LazyLock;

// entries are stemmed exactly like tokenize output
const STOPWORDS_RAW: &str = "the a an this that these those it its to of for in on at by with \
from as and or is are be was were been we our you your here now then into onto up down out \
over all each every any some also just will can do does done has have had which what \
via per current given one two s t";

pub(super) static STOPWORDS: LazyLock<HashSet<String>> = LazyLock::new(|| stemmed(STOPWORDS_RAW));

const STOPWORDS_PT_BR_RAW: &str =
    "o os um uma de do da dos das em no na nos nas para por com e ou que se";

pub(super) static STOPWORDS_PT_BR: LazyLock<HashSet<String>> =
    LazyLock::new(|| stemmed(STOPWORDS_PT_BR_RAW));

const CODE_VERBS_RAW: &str = "set get init initialize initialise setup loop iterate return parse \
check call invoke create make build define declare assign update increment decrement add append \
push pop remove delete insert compute calculate convert cast print log read write open close load \
save store fetch send receive handle process run execute start stop import export include require \
extract wrap unwrap clone copy move allocate free release reset clear flush validate verify test \
try catch throw raise await yield spawn lock unlock acquire sleep wait retry skip use";

pub(super) static CODE_VERBS: LazyLock<HashSet<String>> = LazyLock::new(|| stemmed(CODE_VERBS_RAW));

const CODE_VERBS_PT_BR_RAW: &str = "definir define retorna retornar percorre percorrer \
incrementa incrementar decrementa decrementar adiciona adicionar remover cria criar chama chamar \
calcula calcular converte converter imprime imprimir salva salvar carrega carregar lê ler \
escreve escrever abre abrir fecha fechar valida validar verifica verificar inicializa \
inicializar";

pub(super) static CODE_VERBS_PT_BR: LazyLock<HashSet<String>> =
    LazyLock::new(|| stemmed(CODE_VERBS_PT_BR_RAW));

// block bodies are unseen, so excuse less
const CONSTRUCT_VERBS_RAW: &str = "loop iterate check handle try define declare";

pub(super) static CONSTRUCT_VERBS: LazyLock<HashSet<String>> =
    LazyLock::new(|| stemmed(CONSTRUCT_VERBS_RAW));

// unlike verbs, nouns stay in the denominator
const CODE_NOUNS_RAW: &str = "new variable var function func fn method class struct enum type \
field property prop param parameter arg argument array list vector vec map dict dictionary hash \
string str int integer number bool boolean flag object instance pointer reference ref value result \
error err exception index key element item entry iterator callback closure lambda constant const \
default empty null nil none true false length len size count sum total max min name file path data \
input output";

pub(super) static CODE_NOUNS: LazyLock<HashSet<String>> = LazyLock::new(|| stemmed(CODE_NOUNS_RAW));

const CODE_NOUNS_PT_BR_RAW: &str = "variável função método classe lista mapa dicionário número \
valor resultado erro exceção índice chave elemento contador arquivo caminho dados entrada saída";

pub(super) static CODE_NOUNS_PT_BR: LazyLock<HashSet<String>> =
    LazyLock::new(|| stemmed(CODE_NOUNS_PT_BR_RAW));

// excluding if/when/while here preserves recall
const WHY_MARKERS_RAW: &str = "because since so thus hence therefore otherwise avoid avoids \
workaround hack todo fixme xxx safety see cf http https www issue bug cve rfc not no never only \
unless before after first last but except until must should always still yet instead rather \
without dont doesnt cant wont isnt important critical careful subtle beware warning caution \
danger gotcha tricky intentional intentionally deliberate deliberately purpose temporary legacy \
deprecated compat compatibility";

pub(super) static WHY_MARKERS: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| WHY_MARKERS_RAW.split_whitespace().collect());

// never add unaccented ate: an English word
const WHY_MARKERS_PT_BR_RAW: &str = "não nunca porque pois senão evitar evita gambiarra cuidado \
atenção aviso perigo importante crítico sutil intencional intencionalmente propósito temporário \
legado descontinuado compatibilidade antes depois apenas somente exceto até ainda mas";

pub(super) static WHY_MARKERS_PT_BR: LazyLock<HashSet<&'static str>> =
    LazyLock::new(|| WHY_MARKERS_PT_BR_RAW.split_whitespace().collect());

fn stemmed(raw: &str) -> HashSet<String> {
    raw.split_whitespace().map(stem).collect()
}
